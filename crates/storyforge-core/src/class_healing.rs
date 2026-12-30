use rand_chacha::ChaCha8Rng;

use super::{
    AtomicEffect, CombatAction, CombatTarget, ContentId, DiceGroup, DiceRollRequest, GameEvent,
    GameState, RulesetCatalog, condition_prevents_actions, derive_current_character,
    rejected_command, roll_dice, set_player_hit_points, target_hit_points, validate_effect_roll,
};

struct HealingContext {
    feature: ContentId,
    title: String,
    resource: ContentId,
    uses: crate::CharacterResource,
    die_sides: u8,
    class_level: u8,
    tactical_shift_movement_feet: u16,
    current_hp: i32,
    maximum_hp: i32,
}

fn context(
    state: &GameState,
    ruleset: &RulesetCatalog,
    feature_index: u16,
) -> Result<HealingContext, String> {
    let combat = state.combat.as_ref().ok_or("there is no active duel")?;
    if combat.outcome.is_some()
        || combat.enemy_hp <= 0
        || combat.pending_enemy_attack.is_some()
        || combat.pending_enemy_spell.is_some()
        || combat.pending_condition_resistance.is_some()
        || condition_prevents_actions(combat, CombatTarget::Player, ruleset)
    {
        return Err("the character cannot use a healing feature now".to_owned());
    }
    if combat.bonus_action_used {
        return Err("the bonus action has already been used this round".to_owned());
    }
    let character = state
        .character
        .as_ref()
        .ok_or("a ruleset character is required")?;
    let feature = ruleset
        .features
        .get(usize::from(feature_index))
        .filter(|feature| character.features.contains(&feature.id))
        .ok_or("the character does not have that feature")?;
    let mut effects = feature.effects.iter().filter_map(|effect| match effect {
        AtomicEffect::ClassHealing {
            class,
            resource,
            die_sides,
        } => Some((class, resource, *die_sides)),
        _ => None,
    });
    let (class, resource, die_sides) = effects.next().ok_or("the feature cannot heal")?;
    if effects.next().is_some() || !(2..=100).contains(&die_sides) {
        return Err("the healing feature is invalid".to_owned());
    }
    let class_level = character
        .classes
        .iter()
        .find(|entry| &entry.class_id == class)
        .map(|entry| entry.level)
        .filter(|level| *level > 0)
        .ok_or("the character does not have the granting class")?;
    let tactical_shift_movement_feet = if class_level >= 5
        && combat.setup.movement.is_some()
        && character_has_tactical_shift(character, ruleset, class, resource)
    {
        super::duel_equipment::player_duel_speed(state, combat, ruleset)? / 2
    } else {
        0
    };
    let derived =
        derive_current_character(state, ruleset)?.ok_or("character resources are unavailable")?;
    let uses = *derived
        .resources
        .get(resource)
        .ok_or("the healing resource is unavailable")?;
    if uses.current <= 0 {
        return Err("no healing feature uses remain".to_owned());
    }
    let (current_hp, maximum_hp) = target_hit_points(state, ruleset, CombatTarget::Player)?;
    if current_hp <= 0 || current_hp >= maximum_hp {
        return Err("healing requires a conscious character below maximum hit points".to_owned());
    }
    Ok(HealingContext {
        feature: feature.id.clone(),
        title: feature.title.clone(),
        resource: resource.clone(),
        uses,
        die_sides,
        class_level,
        tactical_shift_movement_feet,
        current_hp,
        maximum_hp,
    })
}

/// Checks for the same-class passive that makes Second Wind grant movement.
fn character_has_tactical_shift(
    character: &crate::CharacterAggregate,
    ruleset: &RulesetCatalog,
    healing_class: &ContentId,
    healing_resource: &ContentId,
) -> bool {
    character.features.iter().any(|feature_id| {
        ruleset
            .features
            .iter()
            .find(|feature| &feature.id == feature_id)
            .is_some_and(|feature| {
                feature.effects.iter().any(|effect| {
                    matches!(effect, AtomicEffect::TacticalShift { class, resource } if class == healing_class && resource == healing_resource)
                })
            })
    })
}

pub(super) fn options<'a>(state: &GameState, ruleset: &'a RulesetCatalog) -> Vec<(u16, &'a str)> {
    ruleset
        .features
        .iter()
        .enumerate()
        .filter_map(|(index, feature)| {
            let index = u16::try_from(index).ok()?;
            context(state, ruleset, index).ok()?;
            Some((index, feature.title.as_str()))
        })
        .collect()
}

pub(super) fn resolve(
    state: &GameState,
    ruleset: &RulesetCatalog,
    feature_index: u16,
    rng: &mut ChaCha8Rng,
) -> Vec<GameEvent> {
    let context = match context(state, ruleset, feature_index) {
        Ok(context) => context,
        Err(reason) => return rejected_command(reason),
    };
    let request = DiceRollRequest {
        label: format!("{} healing", context.title),
        dice: vec![DiceGroup {
            count: 1,
            sides: context.die_sides,
        }],
        modifier: i16::from(context.class_level),
        mode: crate::RollMode::Normal,
        drop_lowest: 0,
        drop_highest: 0,
        d20_floor: None,
    };
    let Some(roll) = roll_dice(rng, &request) else {
        return rejected_command("the healing die could not be rolled".to_owned());
    };
    let current_hp = context
        .current_hp
        .saturating_add(i32::from(roll.total))
        .min(context.maximum_hp);
    let current_resource = crate::CharacterResource {
        current: context.uses.current - 1,
        maximum: context.uses.maximum,
    };
    vec![
        GameEvent::CombatActionDeclared {
            action: CombatAction::UseClassHealing { feature_index },
        },
        GameEvent::DiceRolled {
            roll: Box::new(roll.clone()),
        },
        GameEvent::ClassHealingUsed {
            feature: context.feature,
            feature_title: context.title,
            roll: Box::new(roll),
            previous_resource: context.uses,
            current_resource,
            previous_hp: context.current_hp,
            current_hp,
            tactical_shift_movement_feet: context.tactical_shift_movement_feet,
        },
    ]
}

pub(super) fn apply(state: &mut GameState, ruleset: &RulesetCatalog, event: &GameEvent) {
    let GameEvent::ClassHealingUsed {
        feature,
        feature_title,
        roll,
        previous_resource,
        current_resource,
        previous_hp,
        current_hp,
        tactical_shift_movement_feet,
    } = event
    else {
        return;
    };
    let Some(index) = ruleset
        .features
        .iter()
        .position(|entry| &entry.id == feature)
        .and_then(|index| u16::try_from(index).ok())
    else {
        return;
    };
    let Ok(context) = context(state, ruleset, index) else {
        return;
    };
    let expected_resource = crate::CharacterResource {
        current: context.uses.current - 1,
        maximum: context.uses.maximum,
    };
    let expected_hp = context
        .current_hp
        .saturating_add(i32::from(roll.total))
        .min(context.maximum_hp);
    if *feature_title != context.title
        || roll.request.label != format!("{} healing", context.title)
        || validate_effect_roll(
            roll,
            &[DiceGroup {
                count: 1,
                sides: context.die_sides,
            }],
            i16::from(context.class_level),
        )
        .is_err()
        || *previous_resource != context.uses
        || *current_resource != expected_resource
        || *previous_hp != context.current_hp
        || *current_hp != expected_hp
        || *tactical_shift_movement_feet != context.tactical_shift_movement_feet
    {
        return;
    }
    let Some(character) = state.character.as_mut() else {
        return;
    };
    character
        .resources
        .insert(context.resource, *current_resource);
    set_player_hit_points(state, *current_hp);
    if let Some(combat) = state.combat.as_mut() {
        combat.bonus_action_used = true;
        combat.tactical_shift_movement_remaining_feet = *tactical_shift_movement_feet;
    }
}
