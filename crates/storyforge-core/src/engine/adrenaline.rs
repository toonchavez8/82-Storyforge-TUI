//! Resolve Magical Adrenaline and validate its replay.

use super::short_rest_hit_dice;
use super::{
    Ability, ChaCha8Rng, CombatTarget, DiceRollRequest, GameEvent, GameState, RulesetCatalog,
    ability_modifier, condition_prevents_actions, configured_ability_modifier,
    derive_current_character, rejected_command, roll_dice, set_player_hit_points,
    target_hit_points, validate_effect_roll,
};

#[derive(Debug, Clone)]
struct MagicalAdrenalineContext {
    hit_dice_id: crate::ContentId,
    uses_id: crate::ContentId,
    hit_dice: crate::CharacterResource,
    uses: crate::CharacterResource,
    hit_die_sides: u8,
    constitution_modifier: i16,
    current_hp: i32,
    maximum_hp: i32,
}

fn magical_adrenaline_context(
    state: &GameState,
    ruleset_catalog: &RulesetCatalog,
) -> Result<MagicalAdrenalineContext, String> {
    let combat = state
        .combat
        .as_ref()
        .ok_or_else(|| "Magical Adrenaline can only be used during a duel".to_owned())?;
    if combat.outcome.is_some() {
        return Err("the duel has already ended".to_owned());
    }
    if condition_prevents_actions(combat, CombatTarget::Player, ruleset_catalog) {
        return Err("the caster cannot act while incapacitated".to_owned());
    }
    if combat.bonus_action_used {
        return Err("the bonus action has already been used this round".to_owned());
    }
    let character = state
        .character
        .as_ref()
        .ok_or_else(|| "Magical Adrenaline requires a ruleset-aware character".to_owned())?;
    let feature_id = crate::ContentId::new("ww.feature.school.jinxes.magical-adrenaline")
        .map_err(|error| error.to_string())?;
    if !character.features.contains(&feature_id) {
        return Err("the character does not have Magical Adrenaline".to_owned());
    }
    let [class] = character.classes.as_slice() else {
        return Err("Magical Adrenaline requires one supported class Hit Die pool".to_owned());
    };
    let hit_die_sides = u8::try_from(class.hit_die)
        .ok()
        .filter(|sides| *sides >= 2)
        .ok_or_else(|| "the character's Hit Die is invalid".to_owned())?;
    let hit_dice_id =
        crate::ContentId::new("ww.resource.hit-dice").map_err(|error| error.to_string())?;
    let uses_id = crate::ContentId::new("ww.resource.magical-adrenaline-uses")
        .map_err(|error| error.to_string())?;
    let derived = derive_current_character(state, ruleset_catalog)?;
    let resources = derived
        .as_ref()
        .ok_or_else(|| "character resources are unavailable".to_owned())?
        .resources
        .clone();
    let hit_dice = *resources
        .get(&hit_dice_id)
        .ok_or_else(|| "the ruleset does not define a Hit Dice pool".to_owned())?;
    let uses = *resources
        .get(&uses_id)
        .ok_or_else(|| "the ruleset does not define Magical Adrenaline uses".to_owned())?;
    if hit_dice.current <= 0 {
        return Err("no Hit Dice remain to spend".to_owned());
    }
    if uses.current <= 0 {
        return Err("no Magical Adrenaline uses remain".to_owned());
    }
    let (current_hp, maximum_hp) = target_hit_points(state, ruleset_catalog, CombatTarget::Player)?;
    if current_hp >= maximum_hp {
        return Err("Magical Adrenaline cannot restore hit points while at full health".to_owned());
    }
    let player = state
        .player_character
        .as_ref()
        .ok_or_else(|| "a player character is required for healing".to_owned())?;
    let constitution_modifier =
        match configured_ability_modifier(derived.as_ref(), Ability::Constitution) {
            Ok(Some(modifier)) => modifier,
            Ok(None) => i16::from(ability_modifier(player.abilities.constitution)),
            Err(reason) => return Err(reason),
        };
    Ok(MagicalAdrenalineContext {
        hit_dice_id,
        uses_id,
        hit_dice,
        uses,
        hit_die_sides,
        constitution_modifier,
        current_hp,
        maximum_hp,
    })
}

pub(super) fn use_magical_adrenaline(
    state: &GameState,
    ruleset_catalog: &RulesetCatalog,
    rng: &mut ChaCha8Rng,
) -> Vec<GameEvent> {
    let context = match magical_adrenaline_context(state, ruleset_catalog) {
        Ok(context) => context,
        Err(reason) => return rejected_command(reason),
    };
    let request = DiceRollRequest {
        label: "Magical Adrenaline Hit Die".to_owned(),
        dice: vec![crate::DiceGroup {
            count: 1,
            sides: context.hit_die_sides,
        }],
        modifier: context.constitution_modifier,
        mode: crate::RollMode::Normal,
        drop_lowest: 0,
        drop_highest: 0,
        d20_floor: None,
    };
    let Some(roll) = roll_dice(rng, &request) else {
        return rejected_command("the Hit Die could not be rolled".to_owned());
    };
    let current_hp = context
        .current_hp
        .saturating_add(
            i32::from(roll.total).max(short_rest_hit_dice::minimum_healing(
                state,
                ruleset_catalog,
                context.constitution_modifier,
            )),
        )
        .min(context.maximum_hp);
    let current_hit_dice = crate::CharacterResource {
        current: context.hit_dice.current.saturating_sub(1),
        maximum: context.hit_dice.maximum,
    };
    let current_uses = crate::CharacterResource {
        current: context.uses.current.saturating_sub(1),
        maximum: context.uses.maximum,
    };
    vec![
        GameEvent::DiceRolled {
            roll: Box::new(roll.clone()),
        },
        GameEvent::MagicalAdrenalineUsed {
            roll: Box::new(roll),
            previous_hit_dice: context.hit_dice,
            current_hit_dice,
            previous_uses: context.uses,
            current_uses,
            previous_hp: context.current_hp,
            current_hp,
        },
    ]
}

pub(super) fn apply_magical_adrenaline_event(
    state: &mut GameState,
    ruleset_catalog: &RulesetCatalog,
    event: &GameEvent,
) {
    let GameEvent::MagicalAdrenalineUsed {
        roll,
        previous_hit_dice,
        current_hit_dice,
        previous_uses,
        current_uses,
        previous_hp,
        current_hp,
    } = event
    else {
        return;
    };
    let Ok(context) = magical_adrenaline_context(state, ruleset_catalog) else {
        return;
    };
    let expected_hit_dice = crate::CharacterResource {
        current: context.hit_dice.current.saturating_sub(1),
        maximum: context.hit_dice.maximum,
    };
    let expected_uses = crate::CharacterResource {
        current: context.uses.current.saturating_sub(1),
        maximum: context.uses.maximum,
    };
    let expected_hp = context
        .current_hp
        .saturating_add(
            i32::from(roll.total).max(short_rest_hit_dice::minimum_healing(
                state,
                ruleset_catalog,
                context.constitution_modifier,
            )),
        )
        .min(context.maximum_hp);
    if roll.request.label != "Magical Adrenaline Hit Die"
        || validate_effect_roll(
            roll,
            &[crate::DiceGroup {
                count: 1,
                sides: context.hit_die_sides,
            }],
            context.constitution_modifier,
        )
        .is_err()
        || *previous_hit_dice != context.hit_dice
        || *current_hit_dice != expected_hit_dice
        || *previous_uses != context.uses
        || *current_uses != expected_uses
        || *previous_hp != context.current_hp
        || *current_hp != expected_hp
    {
        return;
    }
    let Some(character) = state.character.as_mut() else {
        return;
    };
    if !short_rest_hit_dice::record_spend(character, context.hit_dice, context.hit_die_sides, 1) {
        return;
    }
    character
        .resources
        .insert(context.hit_dice_id, *current_hit_dice);
    character.resources.insert(context.uses_id, *current_uses);
    set_player_hit_points(state, *current_hp);
    if let Some(combat) = state.combat.as_mut() {
        combat.bonus_action_used = true;
    }
}
