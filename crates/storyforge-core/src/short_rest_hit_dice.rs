use std::collections::BTreeMap;

use rand_chacha::ChaCha8Rng;

use super::{
    GameEvent, GameState, RulesetCatalog, derive_current_character, roll_dice,
    set_player_hit_points, short_rest, target_hit_points,
};
use crate::{
    AtomicEffect, CharacterAggregate, CharacterResource, CombatTarget, DiceGroup, DiceRollRequest,
    RollMode, ShortRestHitDiceOptions,
};

struct Context {
    resource: crate::ContentId,
    dice: CharacterResource,
    sides: u8,
    available: u8,
    modifier: i16,
    minimum: i32,
    reroll_threshold: Option<u8>,
    hp: i32,
    max_hp: i32,
}

fn capacities(character: &CharacterAggregate) -> Result<BTreeMap<u8, u8>, String> {
    let mut dice = BTreeMap::<u8, u8>::new();
    for class in &character.classes {
        let sides = u8::try_from(class.hit_die)
            .ok()
            .filter(|sides| *sides >= 2)
            .ok_or_else(|| "the character's Hit Die is invalid".to_owned())?;
        let count = dice.entry(sides).or_default();
        *count = count
            .checked_add(class.level)
            .ok_or_else(|| "the character has too many Hit Dice".to_owned())?;
    }
    if dice.is_empty() {
        return Err("the character has no class Hit Dice".to_owned());
    }
    Ok(dice)
}

/// Reconciles the pooled resource with the individual dice. Old saves contain
/// only the pool, so assign their spent dice in the original class order.
fn spent_dice(
    character: &CharacterAggregate,
    pool: CharacterResource,
) -> Result<BTreeMap<u8, u8>, String> {
    let capacity = capacities(character)?;
    let total: i32 = capacity.values().map(|count| i32::from(*count)).sum();
    if pool.maximum != total || !(0..=total).contains(&pool.current) {
        return Err("the Hit Dice resource does not match the character's classes".to_owned());
    }
    let mut spent = character.hit_dice_spent_by_size.clone();
    if spent.is_empty() {
        let mut missing = total - pool.current;
        for class in &character.classes {
            let sides = u8::try_from(class.hit_die).map_err(|_| "invalid Hit Die")?;
            let count = missing.min(i32::from(class.level));
            if count > 0 {
                *spent.entry(sides).or_default() +=
                    u8::try_from(count).map_err(|_| "invalid Hit Dice count")?;
                missing -= count;
            }
        }
    }
    if spent
        .iter()
        .any(|(sides, count)| capacity.get(sides).is_none_or(|max| count > max))
        || spent.values().map(|count| i32::from(*count)).sum::<i32>() != total - pool.current
    {
        return Err("the tracked Hit Dice do not match the pooled resource".to_owned());
    }
    spent.retain(|_, count| *count > 0);
    Ok(spent)
}

fn available_dice(
    character: &CharacterAggregate,
    pool: CharacterResource,
) -> Result<BTreeMap<u8, u8>, String> {
    let spent = spent_dice(character, pool)?;
    let mut available = capacities(character)?;
    for (sides, count) in spent {
        if let Some(remaining) = available.get_mut(&sides) {
            *remaining -= count;
        }
    }
    available.retain(|_, count| *count > 0);
    Ok(available)
}

pub(super) fn record_spend(
    character: &mut CharacterAggregate,
    pool: CharacterResource,
    sides: u8,
    count: u8,
) -> bool {
    let Ok(available) = available_dice(character, pool) else {
        return false;
    };
    if count == 0
        || available
            .get(&sides)
            .is_none_or(|remaining| *remaining < count)
    {
        return false;
    }
    let Ok(mut spent) = spent_dice(character, pool) else {
        return false;
    };
    *spent.entry(sides).or_default() += count;
    character.hit_dice_spent_by_size = spent;
    true
}

pub(super) fn recover_dice(
    character: &mut CharacterAggregate,
    previous: CharacterResource,
    current: CharacterResource,
) {
    let Ok(mut spent) = spent_dice(character, previous) else {
        return;
    };
    let mut recovery = current.current.saturating_sub(previous.current).max(0);
    // Recover smaller dice first when the rest does not specify a choice.
    for count in spent.values_mut() {
        let recovered = recovery.min(i32::from(*count));
        *count -= u8::try_from(recovered).unwrap_or(0);
        recovery -= recovered;
    }
    spent.retain(|_, count| *count > 0);
    character.hit_dice_spent_by_size = spent;
}

fn context(
    state: &GameState,
    catalog: &RulesetCatalog,
    selected: Option<u8>,
) -> Result<Context, String> {
    let profile = catalog
        .hit_dice
        .as_ref()
        .ok_or_else(|| "this ruleset does not support spending Hit Dice".to_owned())?;
    let character = state
        .character
        .as_ref()
        .ok_or_else(|| "a ruleset-aware character is required".to_owned())?;
    let derived = derive_current_character(state, catalog)?
        .ok_or_else(|| "character values are unavailable".to_owned())?;
    let dice = *derived
        .resources
        .get(&profile.resource)
        .ok_or_else(|| "the Hit Dice resource is unavailable".to_owned())?;
    let available = available_dice(character, dice)?;
    let sides = match selected {
        Some(sides) if available.contains_key(&sides) => sides,
        Some(_) => return Err("the selected Hit Die is unavailable".to_owned()),
        None => character
            .classes
            .iter()
            .filter_map(|class| u8::try_from(class.hit_die).ok())
            .find(|sides| available.contains_key(sides))
            .ok_or_else(|| "no Hit Dice remain".to_owned())?,
    };
    let modifier = derived
        .ability_modifiers
        .get(&profile.ability)
        .copied()
        .and_then(|value| i16::try_from(value).ok())
        .ok_or_else(|| "the Hit Dice healing ability is unavailable".to_owned())?;
    let minimum = minimum_healing(state, catalog, modifier).max(i32::from(profile.minimum_healing));
    let reroll_threshold = super::character_has_effect(state, catalog, |effect| {
        matches!(effect, AtomicEffect::RerollLowHitDice)
    })
    .then(|| u8::try_from(crate::proficiency_bonus(character.total_level())).unwrap_or(0));
    let (hp, max_hp) = target_hit_points(state, catalog, CombatTarget::Player)?;
    Ok(Context {
        resource: profile.resource.clone(),
        dice,
        sides,
        available: available[&sides],
        modifier,
        minimum,
        reroll_threshold,
        hp,
        max_hp,
    })
}

pub(super) fn minimum_healing(state: &GameState, catalog: &RulesetCatalog, modifier: i16) -> i32 {
    let Some(character) = state.character.as_ref() else {
        return 0;
    };
    catalog
        .features
        .iter()
        .filter(|feature| character.features.contains(&feature.id))
        .flat_map(|feature| &feature.effects)
        .filter_map(|effect| match effect {
            AtomicEffect::MinimumHitDieHealing {
                ability_multiplier,
                minimum,
            } => Some(
                (i32::from(modifier) * i32::from(*ability_multiplier)).max(i32::from(*minimum)),
            ),
            _ => None,
        })
        .max()
        .unwrap_or(0)
}

pub(super) fn options(
    state: &GameState,
    catalog: &RulesetCatalog,
) -> Option<ShortRestHitDiceOptions> {
    choices(state, catalog).into_iter().next()
}

pub(super) fn choices(state: &GameState, catalog: &RulesetCatalog) -> Vec<ShortRestHitDiceOptions> {
    let Ok(context) = context(state, catalog, None) else {
        return Vec::new();
    };
    if context.hp >= context.max_hp {
        return Vec::new();
    }
    let Some(character) = state.character.as_ref() else {
        return Vec::new();
    };
    let Ok(available) = available_dice(character, context.dice) else {
        return Vec::new();
    };
    let mut choices = Vec::new();
    for class in &character.classes {
        let Ok(sides) = u8::try_from(class.hit_die) else {
            continue;
        };
        if let Some(&count) = available.get(&sides)
            && !choices
                .iter()
                .any(|choice: &ShortRestHitDiceOptions| choice.sides == sides)
        {
            choices.push(ShortRestHitDiceOptions {
                sides,
                available: count,
            });
        }
    }
    choices
}

fn request(context: &Context) -> DiceRollRequest {
    DiceRollRequest {
        label: "Short Rest Hit Die".to_owned(),
        dice: vec![DiceGroup {
            count: 1,
            sides: context.sides,
        }],
        modifier: context.modifier,
        mode: RollMode::Normal,
        drop_lowest: 0,
        drop_highest: 0,
        d20_floor: None,
    }
}

fn reroll_request(context: &Context) -> DiceRollRequest {
    let mut request = request(context);
    "Hit Die Reroll".clone_into(&mut request.label);
    request
}

fn needs_reroll(context: &Context, roll: &crate::DiceRoll) -> bool {
    context
        .reroll_threshold
        .is_some_and(|threshold| roll.dice.first().is_some_and(|die| die.value < threshold))
}

fn roll_hit_die(
    context: &Context,
    rng: &mut ChaCha8Rng,
) -> Result<(crate::DiceRoll, Option<crate::DiceRoll>), String> {
    let roll = roll_dice(rng, &request(context))
        .ok_or_else(|| "the Hit Die could not be rolled".to_owned())?;
    let reroll = if needs_reroll(context, &roll) {
        Some(
            roll_dice(rng, &reroll_request(context))
                .ok_or_else(|| "the Hit Die could not be rerolled".to_owned())?,
        )
    } else {
        None
    };
    Ok((roll, reroll))
}

fn effective_total(roll: &crate::DiceRoll, reroll: Option<&crate::DiceRoll>) -> i16 {
    reroll.map_or(roll.total, |replacement| roll.total.max(replacement.total))
}

pub(super) fn spend(
    state: &GameState,
    catalog: &RulesetCatalog,
    selected: Option<u8>,
    rng: &mut ChaCha8Rng,
) -> Result<Vec<GameEvent>, String> {
    let context = context(state, catalog, selected)?;
    if context.dice.current <= 0
        || context.hp >= context.max_hp
        || state.short_rest_hit_dice_spent == Some(u8::MAX)
    {
        return Err("a Hit Die cannot be spent".to_owned());
    }
    let rest = short_rest(state, catalog);
    if let [GameEvent::CommandRejected { reason }] = rest.as_slice() {
        return Err(reason.clone());
    }
    if !rest
        .iter()
        .any(|event| matches!(event, GameEvent::ShortRested { .. }))
    {
        return Err("the short rest would be interrupted".to_owned());
    }
    let (roll, reroll) = roll_hit_die(&context, rng)?;
    let current_hp = context
        .hp
        .saturating_add(i32::from(effective_total(&roll, reroll.as_ref())).max(context.minimum))
        .min(context.max_hp);
    let rerolls = reroll
        .iter()
        .cloned()
        .map(|roll| crate::HitDieReroll { die_index: 0, roll })
        .collect();
    let mut events = vec![
        GameEvent::ShortRestHitDieSpent {
            roll: Box::new(roll.clone()),
            rerolls,
            previous_hit_dice: context.dice,
            current_hit_dice: CharacterResource {
                current: context.dice.current - 1,
                maximum: context.dice.maximum,
            },
            previous_hp: context.hp,
            current_hp,
        },
        GameEvent::DiceRolled {
            roll: Box::new(roll),
        },
    ];
    if let Some(roll) = reroll {
        events.push(GameEvent::DiceRolled {
            roll: Box::new(roll),
        });
    }
    Ok(events)
}

pub(super) fn resolve(
    state: &GameState,
    catalog: &RulesetCatalog,
    count: u8,
    slots: &BTreeMap<u8, u8>,
    rng: &mut ChaCha8Rng,
) -> Result<Vec<GameEvent>, String> {
    let context = context(state, catalog, None)?;
    if count == 0 || count > context.available || context.hp >= context.max_hp {
        return Err("the selected Hit Dice cannot be spent".to_owned());
    }
    let rest = if slots.is_empty() {
        short_rest(state, catalog)
    } else {
        super::short_rest_slot_recovery::resolve(state, catalog, slots)?
    };
    if let [GameEvent::CommandRejected { reason }] = rest.as_slice() {
        return Err(reason.clone());
    }
    if !rest
        .iter()
        .any(|event| matches!(event, GameEvent::ShortRested { .. }))
    {
        return Ok(rest);
    }

    let mut rolls = Vec::with_capacity(usize::from(count));
    let mut rerolls = Vec::new();
    let mut dice_events = Vec::new();
    let mut hp = context.hp;
    for die_index in 0..count {
        let (roll, reroll) = roll_hit_die(&context, rng)?;
        hp = hp
            .saturating_add(i32::from(effective_total(&roll, reroll.as_ref())).max(context.minimum))
            .min(context.max_hp);
        dice_events.push(GameEvent::DiceRolled {
            roll: Box::new(roll.clone()),
        });
        rolls.push(roll);
        if let Some(roll) = reroll {
            dice_events.push(GameEvent::DiceRolled {
                roll: Box::new(roll.clone()),
            });
            rerolls.push(crate::HitDieReroll { die_index, roll });
        }
    }
    let mut events = vec![GameEvent::ShortRestHitDice {
        slots: slots.clone(),
        rolls,
        rerolls,
        previous_hit_dice: context.dice,
        current_hit_dice: CharacterResource {
            current: context.dice.current - i32::from(count),
            maximum: context.dice.maximum,
        },
        previous_hp: context.hp,
        current_hp: hp,
    }];
    events.extend(dice_events);
    events.extend(rest);
    Ok(events)
}

fn validated_totals(
    context: &Context,
    rolls: &[crate::DiceRoll],
    rerolls: &[crate::HitDieReroll],
) -> Option<Vec<i16>> {
    let expected = request(context);
    let replacement_request = reroll_request(context);
    let mut replacements = rerolls.iter();
    let mut totals = Vec::with_capacity(rolls.len());
    for (index, roll) in rolls.iter().enumerate() {
        if roll.request != expected
            || super::validate_effect_roll(roll, &expected.dice, context.modifier).is_err()
        {
            return None;
        }
        let replacement = if needs_reroll(context, roll) {
            let reroll = replacements.next()?;
            if usize::from(reroll.die_index) != index
                || reroll.roll.request != replacement_request
                || super::validate_effect_roll(
                    &reroll.roll,
                    &replacement_request.dice,
                    context.modifier,
                )
                .is_err()
            {
                return None;
            }
            Some(&reroll.roll)
        } else {
            None
        };
        totals.push(effective_total(roll, replacement));
    }
    replacements.next().is_none().then_some(totals)
}

pub(super) fn apply(state: &mut GameState, catalog: &RulesetCatalog, event: &GameEvent) -> bool {
    let GameEvent::ShortRestHitDice {
        rolls,
        rerolls,
        previous_hit_dice,
        current_hit_dice,
        previous_hp,
        current_hp,
        ..
    } = event
    else {
        return false;
    };
    let Some(sides) = rolls
        .first()
        .and_then(|roll| roll.request.dice.first())
        .map(|die| die.sides)
    else {
        return false;
    };
    let Ok(context) = context(state, catalog, Some(sides)) else {
        return false;
    };
    let Ok(count) = i32::try_from(rolls.len()) else {
        return false;
    };
    let Some(totals) = validated_totals(&context, rolls, rerolls) else {
        return false;
    };
    let expected_hp = totals.iter().fold(context.hp, |hp, total| {
        hp.saturating_add(i32::from(*total).max(context.minimum))
            .min(context.max_hp)
    });
    if context.dice != *previous_hit_dice
        || context.hp != *previous_hp
        || count <= 0
        || count > context.dice.current
        || *current_hit_dice
            != (CharacterResource {
                current: context.dice.current - count,
                maximum: context.dice.maximum,
            })
        || *current_hp != expected_hp
    {
        return false;
    }
    let Some(character) = state.character.as_mut() else {
        return false;
    };
    let Ok(count) = u8::try_from(count) else {
        return false;
    };
    if !record_spend(character, context.dice, sides, count) {
        return false;
    }
    character
        .resources
        .insert(context.resource, *current_hit_dice);
    set_player_hit_points(state, *current_hp);
    true
}

pub(super) fn apply_spent(state: &mut GameState, catalog: &RulesetCatalog, event: &GameEvent) {
    let GameEvent::ShortRestHitDieSpent {
        roll,
        rerolls,
        previous_hit_dice,
        current_hit_dice,
        previous_hp,
        current_hp,
    } = event
    else {
        return;
    };
    let Some(count) = state.short_rest_hit_dice_spent.unwrap_or(0).checked_add(1) else {
        return;
    };
    let batch = GameEvent::ShortRestHitDice {
        slots: BTreeMap::new(),
        rolls: vec![*roll.clone()],
        rerolls: rerolls.clone(),
        previous_hit_dice: *previous_hit_dice,
        current_hit_dice: *current_hit_dice,
        previous_hp: *previous_hp,
        current_hp: *current_hp,
    };
    if apply(state, catalog, &batch) {
        state.short_rest_hit_dice_spent = Some(count);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        AbilityDefinition, CharacterAggregate, ClassLevel, ContentId, DerivedDefinition,
        FeatureDefinition, GameCommand, GameEngine, HitDiceProfile, InventoryRules, LootRules,
        MagicRules, ResourceDefinition, RuleFormula, WorldState, apply_events_with_magic_rules,
    };

    fn id(value: &str) -> ContentId {
        ContentId::new(value).unwrap()
    }

    fn fixture(durable: bool, seed: u64) -> GameEngine {
        let ability = id("core.ability.constitution");
        let resource = id("test.resource.hit-dice");
        let feature = id("test.feature.durable");
        let mut catalog = RulesetCatalog {
            hit_dice: Some(HitDiceProfile {
                resource: resource.clone(),
                ability: ability.clone(),
                minimum_healing: 0,
            }),
            ..RulesetCatalog::default()
        };
        catalog.abilities.push(AbilityDefinition {
            id: ability.clone(),
            title: "Constitution".to_owned(),
            abbreviation: "CON".to_owned(),
            minimum: 1,
            maximum: 30,
        });
        catalog.derived.push(DerivedDefinition {
            id: id("core.derived.max_hit_points"),
            title: "Maximum Hit Points".to_owned(),
            formula: RuleFormula::Constant(40),
        });
        catalog.resources.push(ResourceDefinition {
            id: resource.clone(),
            title: "Hit Dice".to_owned(),
            maximum: RuleFormula::TotalLevel,
            recovery: Some("long-rest-half".to_owned()),
            short_rest_recovery: None,
        });
        catalog.features.push(FeatureDefinition {
            id: feature.clone(),
            title: "Durable".to_owned(),
            description: String::new(),
            prerequisites: Vec::new(),
            effects: vec![AtomicEffect::MinimumHitDieHealing {
                ability_multiplier: 2,
                minimum: 2,
            }],
        });
        let mut character = CharacterAggregate::new(id("test.ruleset"), "test".to_owned());
        character.abilities.insert(ability, 18);
        character.classes.push(ClassLevel {
            class_id: id("test.class"),
            level: 4,
            hit_die: 6,
        });
        character.resources.insert(
            resource,
            CharacterResource {
                current: 3,
                maximum: 4,
            },
        );
        if durable {
            character.features.insert(feature);
        }
        let mut state = GameState::new(id("test.scene"));
        state.character = Some(character);
        state.player_character = Some(super::super::tests::combat_character(2, 0));
        state.world = Some(WorldState::new(id("test.location"), true, Vec::new()));
        GameEngine::new_with_magic_rules(
            state,
            seed,
            InventoryRules::default(),
            catalog,
            LootRules::default(),
            MagicRules::default(),
        )
    }

    #[test]
    fn individual_dice_commit_and_resume_before_one_completed_rest() {
        let mut engine = fixture(true, 42);
        let initial = engine.state().clone();
        let mut replayed = initial.clone();
        let first = engine.dispatch(GameCommand::SpendShortRestHitDie);
        assert!(matches!(
            first.first(),
            Some(GameEvent::ShortRestHitDieSpent { .. })
        ));
        assert_eq!(engine.state().short_rest_hit_dice_spent, Some(1));
        assert_eq!(engine.state().world, initial.world);
        let replay = |state: &mut GameState, events: &[GameEvent]| {
            apply_events_with_magic_rules(
                state,
                events,
                &InventoryRules::default(),
                &LootRules::default(),
                &engine.ruleset_catalog,
                &engine.magic_rules,
            );
        };
        replay(&mut replayed, &first);
        assert_eq!(replayed.character, engine.state().character);
        assert_eq!(replayed.short_rest_hit_dice_spent, Some(1));
        let mut forged = first;
        if let Some(GameEvent::ShortRestHitDieSpent { current_hp, .. }) = forged.first_mut() {
            *current_hp += 1;
        }
        let mut unchanged = initial;
        replay(&mut unchanged, &forged);
        assert!(unchanged.short_rest_hit_dice_spent.is_none());
        let catalog = engine.ruleset_catalog.clone();
        let magic = engine.magic_rules.clone();
        let saved: GameState = ron::from_str(&ron::to_string(engine.state()).unwrap()).unwrap();
        let mut resumed = GameEngine::new_with_magic_rules(
            saved,
            42,
            InventoryRules::default(),
            catalog.clone(),
            LootRules::default(),
            magic.clone(),
        );
        assert!(matches!(
            resumed.dispatch(GameCommand::Wait { minutes: 1 }).first(),
            Some(GameEvent::CommandRejected { .. })
        ));
        let second = resumed.dispatch(GameCommand::SpendShortRestHitDie);
        assert_eq!(resumed.state().short_rest_hit_dice_spent, Some(2));
        apply_events_with_magic_rules(
            &mut replayed,
            &second,
            &InventoryRules::default(),
            &LootRules::default(),
            &catalog,
            &magic,
        );
        let finished = resumed.dispatch(GameCommand::ShortRest);
        assert!(
            finished
                .iter()
                .any(|event| matches!(event, GameEvent::ShortRested { .. }))
        );
        apply_events_with_magic_rules(
            &mut replayed,
            &finished,
            &InventoryRules::default(),
            &LootRules::default(),
            &catalog,
            &magic,
        );
        assert_eq!(replayed.short_rest_hit_dice_spent, None);
        assert_eq!(replayed.character, resumed.state().character);
        assert_eq!(replayed.world, resumed.state().world);
        assert_eq!(replayed.rng_counter, resumed.state().rng_counter);
    }

    #[test]
    fn multiclass_dice_are_selected_replayed_and_recovered_by_size() {
        let mut engine = fixture(false, 42);
        let resource = id("test.resource.hit-dice");
        engine.ruleset_catalog.resources[0].recovery = Some("long-rest-half".to_owned());
        let character = engine.state.character.as_mut().unwrap();
        character.classes[0].level = 2;
        character.classes[0].hit_die = 10;
        character.classes.push(ClassLevel {
            class_id: id("test.other-class"),
            level: 2,
            hit_die: 6,
        });
        // A pre-tracking save has one spent die, assigned to the first class.
        assert!(character.hit_dice_spent_by_size.is_empty());
        let mut replayed = engine.state().clone();
        let choices = engine.short_rest_hit_dice_choices();
        assert_eq!(
            choices
                .iter()
                .map(|die| (die.sides, die.available))
                .collect::<Vec<_>>(),
            [(10, 1), (6, 2)]
        );
        let before = engine.state().clone();
        assert!(matches!(
            engine
                .dispatch(GameCommand::SpendShortRestHitDieOf { sides: 8 })
                .first(),
            Some(GameEvent::CommandRejected { .. })
        ));
        assert_eq!(engine.state().character, before.character);
        assert_eq!(engine.state().rng_counter, before.rng_counter);
        assert_eq!(engine.state().player_character, before.player_character);
        for sides in [6, 10] {
            let events = engine.dispatch(GameCommand::SpendShortRestHitDieOf { sides });
            assert!(matches!(
                events.first(),
                Some(GameEvent::ShortRestHitDieSpent { .. })
            ));
            apply_events_with_magic_rules(
                &mut replayed,
                &events,
                &InventoryRules::default(),
                &LootRules::default(),
                &engine.ruleset_catalog,
                &MagicRules::default(),
            );
            assert_eq!(replayed.character, engine.state().character);
        }
        let character = engine.state().character.as_ref().unwrap();
        assert_eq!(character.hit_dice_spent_by_size, [(6, 1), (10, 2)].into());
        assert_eq!(character.resources[&resource].current, 1);
        assert_eq!(engine.short_rest_hit_dice_choices()[0].sides, 6);

        let saved: GameState = ron::from_str(&ron::to_string(engine.state()).unwrap()).unwrap();
        let mut resumed = GameEngine::new_with_magic_rules(
            saved,
            42,
            InventoryRules::default(),
            engine.ruleset_catalog.clone(),
            LootRules::default(),
            MagicRules::default(),
        );
        let finished = resumed.dispatch(GameCommand::ShortRest);
        let rested = resumed.dispatch(GameCommand::Rest);
        for events in [&finished, &rested] {
            apply_events_with_magic_rules(
                &mut replayed,
                events,
                &InventoryRules::default(),
                &LootRules::default(),
                &engine.ruleset_catalog,
                &MagicRules::default(),
            );
        }
        let character = resumed.state().character.as_ref().unwrap();
        assert_eq!(character.resources[&resource].current, 3);
        assert_eq!(character.hit_dice_spent_by_size, [(10, 1)].into());
        assert_eq!(replayed.character, resumed.state().character);
        assert_eq!(
            available_dice(character, character.resources[&resource]).unwrap(),
            [(6, 2), (10, 1)].into()
        );
    }

    fn survivalist_fixture(seed: u64, active: bool) -> GameEngine {
        let mut engine = fixture(active, seed);
        engine.ruleset_catalog.features[0].effects = vec![AtomicEffect::RerollLowHitDice];
        let character = engine.state.character.as_mut().unwrap();
        character.classes[0].level = 9;
        let pool = character.resources.values_mut().next().unwrap();
        *pool = CharacterResource {
            current: 8,
            maximum: 9,
        };
        engine
    }

    #[test]
    fn survivalist_rerolls_only_low_faces_once_and_replays() {
        let mut saw_low = false;
        let mut saw_boundary = false;
        let mut saw_lower_replacement = false;
        let mut saw_higher_replacement = false;
        for seed in 0..64 {
            for active in [false, true] {
                let mut engine = survivalist_fixture(seed, active);
                let before = engine.state().clone();
                let events = engine.dispatch(GameCommand::ShortRestWithHitDice {
                    count: 3,
                    slots: BTreeMap::new(),
                });
                let Some(GameEvent::ShortRestHitDice {
                    rolls,
                    rerolls,
                    current_hp,
                    ..
                }) = events.first()
                else {
                    panic!("expected Hit Dice: {events:?}")
                };
                let mut expected_hp = 2;
                let mut expected_rerolls = 0;
                for (index, roll) in rolls.iter().enumerate() {
                    let face = roll.dice[0].value;
                    saw_boundary |= active && face == 4;
                    let replacement = rerolls
                        .iter()
                        .find(|entry| usize::from(entry.die_index) == index);
                    assert_eq!(replacement.is_some(), active && face < 4);
                    if let Some(replacement) = replacement {
                        saw_low = true;
                        saw_lower_replacement |= replacement.roll.total < roll.total;
                        saw_higher_replacement |= replacement.roll.total > roll.total;
                        expected_rerolls += 1;
                    }
                    expected_hp += i32::from(
                        replacement.map_or(roll.total, |entry| roll.total.max(entry.roll.total)),
                    )
                    .max(0);
                }
                assert_eq!(rerolls.len(), expected_rerolls);
                assert_eq!(*current_hp, expected_hp.min(40));
                assert_eq!(
                    events
                        .iter()
                        .filter(|event| matches!(event, GameEvent::DiceRolled { .. }))
                        .count(),
                    3 + expected_rerolls
                );
                let mut replayed = before.clone();
                apply_events_with_magic_rules(
                    &mut replayed,
                    &events,
                    &InventoryRules::default(),
                    &LootRules::default(),
                    &engine.ruleset_catalog,
                    &MagicRules::default(),
                );
                assert_eq!(replayed.character, engine.state().character);
                assert_eq!(replayed.player_character, engine.state().player_character);
                assert_eq!(replayed.rng_counter, engine.state().rng_counter);
                if !rerolls.is_empty() {
                    let mut forged = events.clone();
                    if let Some(GameEvent::ShortRestHitDice { rerolls, .. }) = forged.first_mut() {
                        rerolls[0].die_index = u8::MAX;
                    }
                    let mut rejected = before.clone();
                    apply_events_with_magic_rules(
                        &mut rejected,
                        &forged,
                        &InventoryRules::default(),
                        &LootRules::default(),
                        &engine.ruleset_catalog,
                        &MagicRules::default(),
                    );
                    assert_eq!(rejected.player_character.as_ref().unwrap().hp, 2);
                    assert_eq!(rejected.character, before.character);
                }
            }
        }
        assert!(saw_low && saw_boundary && saw_lower_replacement && saw_higher_replacement);
    }

    #[test]
    fn survivalist_individual_reroll_resumes_and_keeps_the_higher_face() {
        let mut found = false;
        for seed in 0..64 {
            let mut engine = survivalist_fixture(seed, true);
            let before = engine.state().clone();
            let events = engine.dispatch(GameCommand::SpendShortRestHitDie);
            let Some(GameEvent::ShortRestHitDieSpent {
                roll,
                rerolls,
                previous_hp,
                current_hp,
                ..
            }) = events.first()
            else {
                panic!("expected individual Hit Die")
            };
            if let Some(replacement) = rerolls.first() {
                found = true;
                assert!(roll.dice[0].value < 4);
                assert_eq!(
                    *current_hp,
                    *previous_hp + i32::from(roll.total.max(replacement.roll.total)).max(0)
                );
                let mut replayed = before;
                apply_events_with_magic_rules(
                    &mut replayed,
                    &events,
                    &InventoryRules::default(),
                    &LootRules::default(),
                    &engine.ruleset_catalog,
                    &MagicRules::default(),
                );
                assert_eq!(replayed.character, engine.state().character);
                assert_eq!(replayed.player_character, engine.state().player_character);
                assert_eq!(replayed.rng_counter, engine.state().rng_counter);
                assert_eq!(replayed.short_rest_hit_dice_spent, Some(1));
                let saved: GameState =
                    ron::from_str(&ron::to_string(engine.state()).unwrap()).unwrap();
                assert_eq!(saved.short_rest_hit_dice_spent, Some(1));
                assert_eq!(saved.character, engine.state().character);
                break;
            }
        }
        assert!(found);
    }

    #[test]
    fn durable_applies_the_floor_to_each_die_and_replays() {
        let mut saw_floor = false;
        for seed in 0..24 {
            for durable in [false, true] {
                let mut engine = fixture(durable, seed);
                let before = engine.state().clone();
                let events = engine.dispatch(GameCommand::ShortRestWithHitDice {
                    count: 2,
                    slots: BTreeMap::new(),
                });
                let Some(GameEvent::ShortRestHitDice {
                    rolls,
                    previous_hit_dice,
                    current_hit_dice,
                    previous_hp,
                    current_hp,
                    ..
                }) = events.first()
                else {
                    panic!("expected Hit Dice healing: {events:?}");
                };
                assert_eq!(previous_hit_dice.current, 3);
                assert_eq!(current_hit_dice.current, 1);
                assert_eq!(*previous_hp, 2);
                let expected = rolls
                    .iter()
                    .map(|roll| {
                        if durable && roll.total < 8 {
                            saw_floor = true;
                        }
                        i32::from(roll.total).max(if durable { 8 } else { 0 })
                    })
                    .sum::<i32>()
                    + 2;
                assert_eq!(*current_hp, expected);
                assert_eq!(
                    engine.state().player_character.as_ref().unwrap().hp,
                    expected
                );
                assert_eq!(
                    engine.state().world.as_ref().unwrap().clock.total_minutes,
                    60
                );
                let mut replayed = before.clone();
                apply_events_with_magic_rules(
                    &mut replayed,
                    &events,
                    &InventoryRules::default(),
                    &LootRules::default(),
                    &engine.ruleset_catalog,
                    &MagicRules::default(),
                );
                assert_eq!(replayed.character, engine.state().character);
                assert_eq!(replayed.player_character, engine.state().player_character);
                assert_eq!(replayed.world, engine.state().world);
                let mut altered = events.clone();
                if let Some(GameEvent::ShortRestHitDice { current_hp, .. }) = altered.first_mut() {
                    *current_hp += 1;
                }
                let mut rejected = before;
                apply_events_with_magic_rules(
                    &mut rejected,
                    &altered,
                    &InventoryRules::default(),
                    &LootRules::default(),
                    &engine.ruleset_catalog,
                    &MagicRules::default(),
                );
                assert_eq!(rejected.player_character.as_ref().unwrap().hp, 2);
            }
        }
        assert!(saw_floor);
    }

    #[test]
    fn long_rest_recovers_the_configured_hit_dice_amount() {
        for (recovery, expected) in [("long-rest-half", 1), ("long-rest", 3)] {
            let mut engine = fixture(false, 42);
            let resource = id("test.resource.hit-dice");
            engine.ruleset_catalog.resources[0].recovery = Some(recovery.to_owned());
            let character = engine.state.character.as_mut().unwrap();
            character.classes[0].level = 3;
            character.resources.insert(
                resource.clone(),
                CharacterResource {
                    current: 0,
                    maximum: 3,
                },
            );
            let before = engine.state().clone();
            let events = engine.dispatch(GameCommand::Rest);
            assert_eq!(
                engine.state().character.as_ref().unwrap().resources[&resource].current,
                expected
            );
            let mut replayed = before;
            apply_events_with_magic_rules(
                &mut replayed,
                &events,
                &InventoryRules::default(),
                &LootRules::default(),
                &engine.ruleset_catalog,
                &MagicRules::default(),
            );
            assert_eq!(replayed.character, engine.state().character);
        }
    }

    #[test]
    fn ruleset_minimum_healing_applies_to_each_die_and_replays() {
        for minimum in [0, 1] {
            let mut saw_nonpositive = false;
            for seed in 0..16 {
                let mut engine = fixture(false, seed);
                engine
                    .ruleset_catalog
                    .hit_dice
                    .as_mut()
                    .unwrap()
                    .minimum_healing = minimum;
                engine
                    .state
                    .character
                    .as_mut()
                    .unwrap()
                    .abilities
                    .insert(id("core.ability.constitution"), 3);
                let before = engine.state().clone();
                let events = engine.dispatch(GameCommand::ShortRestWithHitDice {
                    count: 2,
                    slots: BTreeMap::new(),
                });
                let Some(GameEvent::ShortRestHitDice {
                    rolls, current_hp, ..
                }) = events.first()
                else {
                    panic!("expected Hit Dice healing: {events:?}");
                };
                saw_nonpositive |= rolls.iter().any(|roll| roll.total <= 0);
                let healing: i32 = rolls
                    .iter()
                    .map(|roll| i32::from(roll.total).max(i32::from(minimum)))
                    .sum();
                assert_eq!(*current_hp, 2 + healing);
                let mut replayed = before;
                apply_events_with_magic_rules(
                    &mut replayed,
                    &events,
                    &InventoryRules::default(),
                    &LootRules::default(),
                    &engine.ruleset_catalog,
                    &MagicRules::default(),
                );
                assert_eq!(replayed.player_character, engine.state().player_character);
                assert_eq!(replayed.character, engine.state().character);
            }
            assert!(saw_nonpositive);
        }
    }

    #[test]
    fn invalid_hit_dice_and_unsafe_rest_preserve_state_and_rng() {
        let mut engine = fixture(true, 42);
        assert_eq!(engine.short_rest_hit_dice_options().unwrap().available, 3);
        for count in [0, 4] {
            let before = engine.state().clone();
            let events = engine.dispatch(GameCommand::ShortRestWithHitDice {
                count,
                slots: BTreeMap::new(),
            });
            assert!(matches!(
                events.as_slice(),
                [GameEvent::CommandRejected { .. }]
            ));
            assert_eq!(engine.state().character, before.character);
            assert_eq!(engine.state().rng_counter, before.rng_counter);
        }
        let (mut state, catalog) = (engine.state().clone(), engine.ruleset_catalog.clone());
        state.world.as_mut().unwrap().can_rest = false;
        let mut rng = super::super::rng_from_state(&state);
        assert!(resolve(&state, &catalog, 1, &BTreeMap::new(), &mut rng).is_err());
    }

    #[test]
    fn hit_dice_and_slot_recovery_share_one_rest() {
        let mut engine = fixture(true, 42);
        let recovery = id("test.resource.recovery");
        engine.ruleset_catalog.resources.push(ResourceDefinition {
            id: recovery.clone(),
            title: "Recovery".to_owned(),
            maximum: RuleFormula::Constant(1),
            recovery: Some("long-rest".to_owned()),
            short_rest_recovery: None,
        });
        engine
            .ruleset_catalog
            .magic_profiles
            .push(crate::ClassMagicProfile {
                class_id: id("test.class"),
                maximum_spell_level: 1,
                preparation: crate::SpellPreparation::KnownSpells,
                preparation_capacity: None,
                allow_cantrip_replacements: false,
                allow_cantrip_exchange_on_long_rest: false,
                short_rest_prepared_exchange_minimum_level: None,
                short_rest_slot_recovery: Some(crate::ShortRestSlotRecoveryProfile {
                    resource: recovery.clone(),
                    minimum_class_level: 1,
                    maximum_slot_level: 1,
                    budget: crate::SlotRecoveryBudget::Fixed(1),
                }),
                metamagic_category: None,
                flexible_casting: None,
                fierce_spell: None,
                resistant_spell: None,
                spell_grants: Vec::new(),
                class_progression: Vec::new(),
                slot_progression: Vec::new(),
            });
        let character = engine.state.character.as_mut().unwrap();
        character.resources.insert(
            recovery.clone(),
            CharacterResource {
                current: 1,
                maximum: 1,
            },
        );
        character.spellcasting.slots.insert(
            1,
            CharacterResource {
                current: 0,
                maximum: 2,
            },
        );
        let before = engine.state().clone();
        let events = engine.dispatch(GameCommand::ShortRestWithHitDice {
            count: 1,
            slots: [(1, 1)].into(),
        });
        assert!(matches!(
            events.first(),
            Some(GameEvent::ShortRestHitDice { .. })
        ));
        let character = engine.state().character.as_ref().unwrap();
        assert_eq!(
            character.resources[&id("test.resource.hit-dice")].current,
            2
        );
        assert_eq!(character.resources[&recovery].current, 0);
        assert_eq!(character.spellcasting.slots[&1].current, 1);
        assert_eq!(
            engine.state().world.as_ref().unwrap().clock.total_minutes,
            60
        );
        let mut replayed = before;
        apply_events_with_magic_rules(
            &mut replayed,
            &events,
            &InventoryRules::default(),
            &LootRules::default(),
            &engine.ruleset_catalog,
            &MagicRules::default(),
        );
        assert_eq!(replayed.character, engine.state().character);
        assert_eq!(replayed.player_character, engine.state().player_character);
    }

    #[test]
    #[expect(
        clippy::too_many_lines,
        reason = "the combined rest verifies its complete replay and rejection paths"
    )]
    fn prepared_spell_exchange_shares_rest_and_replays_atomically() {
        let mut engine = fixture(false, 42);
        let class = id("test.class");
        let recovery = id("test.resource.recovery");
        let first = id("test.spell.first");
        let second = id("test.spell.second");
        let cantrip = id("test.spell.cantrip");
        let bonus = id("test.spell.bonus");
        for (spell, level) in [(&first, 1), (&second, 1), (&cantrip, 0), (&bonus, 1)] {
            engine.ruleset_catalog.spells.push(crate::SpellDefinition {
                id: spell.clone(),
                title: "Test spell".to_owned(),
                level,
                school: "Test".to_owned(),
                tags: Vec::new(),
                description: "Test spell.".to_owned(),
                ritual: false,
                effects: Vec::new(),
                casting: crate::SpellCasting::default(),
                cantrip_scaling: Vec::new(),
                upcast: Vec::new(),
            });
        }
        engine.ruleset_catalog.resources.push(ResourceDefinition {
            id: recovery.clone(),
            title: "Recovery".to_owned(),
            maximum: RuleFormula::Constant(1),
            recovery: Some("long-rest".to_owned()),
            short_rest_recovery: None,
        });
        engine
            .ruleset_catalog
            .magic_profiles
            .push(crate::ClassMagicProfile {
                class_id: class.clone(),
                maximum_spell_level: 1,
                preparation: crate::SpellPreparation::Prepared { capacity: 1 },
                preparation_capacity: None,
                allow_cantrip_replacements: false,
                allow_cantrip_exchange_on_long_rest: false,
                short_rest_prepared_exchange_minimum_level: Some(5),
                short_rest_slot_recovery: Some(crate::ShortRestSlotRecoveryProfile {
                    resource: recovery.clone(),
                    minimum_class_level: 1,
                    maximum_slot_level: 1,
                    budget: crate::SlotRecoveryBudget::Fixed(1),
                }),
                metamagic_category: None,
                flexible_casting: None,
                fierce_spell: None,
                resistant_spell: None,
                spell_grants: vec![crate::SpellGrant {
                    source: class,
                    spells: vec![
                        first.clone(),
                        second.clone(),
                        cantrip.clone(),
                        bonus.clone(),
                    ],
                }],
                class_progression: Vec::new(),
                slot_progression: Vec::new(),
            });
        let character = engine.state.character.as_mut().unwrap();
        character.spellcasting.known_spells = vec![
            first.clone(),
            second.clone(),
            cantrip.clone(),
            bonus.clone(),
        ];
        character.spellcasting.prepared_spells = vec![first.clone()];
        character.spellcasting.bonus_spells = vec![bonus.clone()];
        assert!(engine.short_rest_spell_exchanges().is_empty());
        let character = engine.state.character.as_mut().unwrap();
        character.classes[0].level = 5;
        character.resources.insert(
            recovery.clone(),
            CharacterResource {
                current: 1,
                maximum: 1,
            },
        );
        character.spellcasting.slots.insert(
            1,
            CharacterResource {
                current: 0,
                maximum: 2,
            },
        );
        let exchange = crate::ShortRestSpellExchange {
            previous: first.clone(),
            replacement: second.clone(),
        };
        assert_eq!(engine.short_rest_spell_exchanges(), vec![exchange.clone()]);
        let before = engine.state().clone();
        let invalid = crate::ShortRestSpellExchange {
            previous: first,
            replacement: cantrip,
        };
        let rejected = engine.dispatch(GameCommand::ShortRestWithSpellExchange {
            exchange: invalid,
            hit_dice: 1,
            slots: [(1, 1)].into(),
        });
        assert!(matches!(
            rejected.as_slice(),
            [GameEvent::CommandRejected { .. }]
        ));
        let mut unchanged = before.clone();
        unchanged.event_log.clone_from(&engine.state().event_log);
        assert_eq!(engine.state(), &unchanged);
        let events = engine.dispatch(GameCommand::ShortRestWithSpellExchange {
            exchange: exchange.clone(),
            hit_dice: 1,
            slots: [(1, 1)].into(),
        });
        assert!(matches!(
            events.first(),
            Some(GameEvent::ShortRestSpellExchange { .. })
        ));
        let character = engine.state().character.as_ref().unwrap();
        assert_eq!(character.spellcasting.prepared_spells, vec![second]);
        assert_eq!(character.spellcasting.slots[&1].current, 1);
        assert_eq!(character.resources[&recovery].current, 0);
        assert_eq!(
            engine.state().world.as_ref().unwrap().clock.total_minutes,
            60
        );
        let restored: Vec<GameEvent> = ron::from_str(&ron::to_string(&events).unwrap()).unwrap();
        let mut replay = before.clone();
        apply_events_with_magic_rules(
            &mut replay,
            &restored,
            &InventoryRules::default(),
            &LootRules::default(),
            &engine.ruleset_catalog,
            &MagicRules::default(),
        );
        let mut expected = engine.state().clone();
        expected.event_log.clone_from(&before.event_log);
        assert_eq!(replay, expected);
        let mut truncated = before.clone();
        apply_events_with_magic_rules(
            &mut truncated,
            &restored[..restored.len() - 1],
            &InventoryRules::default(),
            &LootRules::default(),
            &engine.ruleset_catalog,
            &MagicRules::default(),
        );
        assert_eq!(truncated, before);
        let mut forged = before.clone();
        let mut altered = restored;
        if let Some(GameEvent::ShortRestSpellExchange { exchange, .. }) = altered.first_mut() {
            exchange.replacement = bonus;
        }
        apply_events_with_magic_rules(
            &mut forged,
            &altered,
            &InventoryRules::default(),
            &LootRules::default(),
            &engine.ruleset_catalog,
            &MagicRules::default(),
        );
        assert_eq!(forged, before);
        let mut unsafe_state = before;
        unsafe_state.world.as_mut().unwrap().can_rest = false;
        let mut rng = super::super::rng_from_state(&unsafe_state);
        assert!(
            super::super::short_rest_spell_exchange::resolve(
                &unsafe_state,
                &engine.ruleset_catalog,
                &MagicRules::default(),
                &exchange,
                1,
                &[(1, 1)].into(),
                &mut rng,
            )
            .is_err()
        );
    }
}
