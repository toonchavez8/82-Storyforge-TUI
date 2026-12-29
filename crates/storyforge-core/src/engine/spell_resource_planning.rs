//! Plan spell resource, exhaustion, and scene flag effects.

use super::{
    CombatTarget, DiceRoll, GameState, RulesetCatalog, SpellEffectApplication,
    validate_character_resource,
};

pub(super) fn resolve_resource_spell_effect(
    state: &GameState,
    target: CombatTarget,
    resource: &crate::ContentId,
    amount: u16,
) -> Result<(SpellEffectApplication, Option<DiceRoll>), String> {
    if target != CombatTarget::Player {
        return Err("resource effects can only target the player character".to_owned());
    }
    let Some(current) = state
        .character
        .as_ref()
        .and_then(|character| character.resources.get(resource))
        .copied()
    else {
        return Err(format!(
            "resource `{resource}` is not available to the character"
        ));
    };
    validate_character_resource(current)?;
    let next = current
        .current
        .saturating_add(i32::from(amount))
        .min(current.maximum);
    Ok((
        SpellEffectApplication::ResourceRestored {
            resource: resource.clone(),
            previous: current,
            current: crate::CharacterResource {
                current: next,
                maximum: current.maximum,
            },
        },
        None,
    ))
}

pub(super) fn resolve_exhaustion_spell_effect(
    state: &GameState,
    ruleset_catalog: &RulesetCatalog,
    target: CombatTarget,
    levels: u8,
    maximum: u8,
) -> Result<(SpellEffectApplication, Option<DiceRoll>), String> {
    let profile_maximum = ruleset_catalog
        .exhaustion
        .as_ref()
        .map_or(maximum, |profile| profile.maximum_level);
    if target == CombatTarget::Player && ruleset_catalog.exhaustion.is_none() {
        return Err("the active ruleset does not define character exhaustion".to_owned());
    }
    let maximum = maximum.min(profile_maximum);
    let previous_levels = match target {
        CombatTarget::Player => {
            state
                .character
                .as_ref()
                .ok_or_else(|| {
                    "a persistent character is required for player exhaustion".to_owned()
                })?
                .exhaustion_levels
        }
        CombatTarget::Enemy => state
            .combat
            .as_ref()
            .map(|combat| combat.enemy_exhaustion_levels)
            .ok_or_else(|| "opponent exhaustion requires an active duel".to_owned())?,
        CombatTarget::AdditionalOpponent(_) => {
            return Err("additional opponents do not yet track exhaustion".to_owned());
        }
        CombatTarget::Ally(_) => {
            return Err("encounter allies do not yet track exhaustion".to_owned());
        }
    };
    let current_levels = next_exhaustion_level(previous_levels, levels, maximum)?;
    Ok((
        SpellEffectApplication::ExhaustionChanged {
            target,
            previous_levels,
            current_levels,
            maximum,
        },
        None,
    ))
}

pub(super) fn next_exhaustion_level(previous: u8, levels: u8, maximum: u8) -> Result<u8, String> {
    if levels == 0 || maximum == 0 || maximum < levels {
        return Err("exhaustion effect has an invalid level or cap".to_owned());
    }
    if previous > maximum {
        return Err("current exhaustion already exceeds this effect's cap".to_owned());
    }
    Ok(previous.saturating_add(levels).min(maximum))
}

pub(super) fn resolve_scene_flag_spell_effect(
    state: &GameState,
    key: &str,
    value: i32,
    add: bool,
) -> Result<(SpellEffectApplication, Option<DiceRoll>), String> {
    let previous = state.flags.get(key).copied();
    let current = if add {
        previous
            .unwrap_or_default()
            .checked_add(value)
            .ok_or_else(|| format!("spell effect overflows story flag `{key}`"))?
    } else {
        value
    };
    Ok((
        SpellEffectApplication::SceneFlagChanged {
            key: key.to_owned(),
            previous,
            current,
        },
        None,
    ))
}
