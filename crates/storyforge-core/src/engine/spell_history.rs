//! Resolve spell history and shared command checks.

use super::{
    ChaCha8Rng, DiceRollRequest, GameEvent, GameState, MagicRules, RulesetCatalog,
    SpellCastResolution, SpellEffect, derive_character_in_state, roll_dice,
};

pub(super) fn magic_rejection(error: &crate::MagicError) -> GameEvent {
    GameEvent::Magic(Box::new(vec![crate::MagicEvent::MagicCommandRejected {
        reason: error.to_string(),
    }]))
}

pub(super) fn spell_cast_resolution_from_magic_events(
    events: &[crate::MagicEvent],
) -> Option<&SpellCastResolution> {
    events.iter().find_map(|event| match event {
        crate::MagicEvent::SpellCastResolved { resolution } => Some(resolution),
        _ => None,
    })
}

pub(super) fn spell_cast_resolution_from_game_event(
    event: &GameEvent,
) -> Option<&SpellCastResolution> {
    match event {
        GameEvent::Magic(events) => spell_cast_resolution_from_magic_events(events),
        GameEvent::CipherSpellCast { magic_events, .. } => {
            spell_cast_resolution_from_magic_events(magic_events)
        }
        GameEvent::TargetedSpellCast(cast) => {
            spell_cast_resolution_from_magic_events(&cast.magic_events)
        }
        GameEvent::CombatSpellCastingChecked {
            delayed: Some(pending),
            ..
        } => spell_cast_resolution_from_magic_events(&pending.cast.magic_events),
        _ => None,
    }
}

pub(super) fn is_prior_incantato_cast(
    resolution: &SpellCastResolution,
    ruleset_catalog: &RulesetCatalog,
) -> bool {
    ruleset_catalog
        .spells
        .iter()
        .find(|spell| spell.id == resolution.spell)
        .is_some_and(|spell| spell.effects.contains(&SpellEffect::PriorIncantato))
}

pub(super) fn resolve_prior_incantato_history(
    events: &mut [crate::MagicEvent],
    state: &GameState,
    ruleset_catalog: &RulesetCatalog,
) -> Result<(), String> {
    let Some(resolution) = events.iter_mut().find_map(|event| match event {
        crate::MagicEvent::SpellCastResolved { resolution } => Some(resolution),
        _ => None,
    }) else {
        return Ok(());
    };
    if !resolution.effects.contains(&SpellEffect::PriorIncantato) {
        return Ok(());
    }

    let prior_casts = state
        .event_log
        .iter()
        .rev()
        .filter_map(spell_cast_resolution_from_game_event)
        .collect::<Vec<_>>();
    let consecutive_prior_casts = prior_casts
        .iter()
        .take_while(|cast| is_prior_incantato_cast(cast, ruleset_catalog))
        .count();
    if consecutive_prior_casts >= 3 {
        return Err(
            "Prior Incantato can only be cast three consecutive times with the same wand"
                .to_owned(),
        );
    }

    resolution.prior_incantato_reveal = prior_casts
        .iter()
        .filter(|cast| !is_prior_incantato_cast(cast, ruleset_catalog))
        .nth(consecutive_prior_casts)
        .map(|cast| cast.spell.clone());
    Ok(())
}

pub(super) fn scene_flag_spell_updates(
    flags: &std::collections::BTreeMap<String, i32>,
    resolution: &SpellCastResolution,
) -> Result<Vec<(String, i32)>, crate::MagicError> {
    let mut projected = flags.clone();
    let mut updates = Vec::new();

    for effect in &resolution.effects {
        let (key, value, add) = match effect {
            SpellEffect::SceneFlag { key, value, add } => (key, value, add),
            SpellEffect::PointWandNorth | SpellEffect::PriorIncantato => continue,
            _ => return Err(crate::MagicError::UnsupportedEffectContext),
        };
        let next = if *add {
            projected
                .get(key)
                .copied()
                .unwrap_or_default()
                .checked_add(*value)
                .ok_or_else(|| crate::MagicError::SceneFlagOverflow(key.clone()))?
        } else {
            *value
        };
        projected.insert(key.clone(), next);
        updates.push((key.clone(), next));
    }

    Ok(updates)
}

pub(super) fn magic_rules_for_state(
    fallback: &MagicRules,
    ruleset_catalog: &RulesetCatalog,
    state: &GameState,
) -> Result<MagicRules, crate::MagicError> {
    let mut rules = state
        .character
        .as_ref()
        .map(|character| ruleset_catalog.magic_rules_for_character(character))
        .transpose()?
        .flatten()
        .unwrap_or_else(|| fallback.clone());
    // The condition still gates legacy preparation events. Live preparation
    // also has to pass the long-rest command's checks.
    let preparation_allowed = state
        .world
        .as_ref()
        .is_some_and(|world| world.can_rest && world.journey.is_none());
    rules.set_preparation_window_open(preparation_allowed);
    rules.set_learning_window_open(false);
    Ok(rules)
}

/// Resolves a visible scene choice, including effects and an optional check.
pub(super) fn derive_current_character(
    state: &GameState,
    ruleset_catalog: &RulesetCatalog,
) -> Result<Option<crate::DerivedCharacter>, String> {
    state
        .character
        .as_ref()
        .map(|character| {
            derive_character_in_state(character, ruleset_catalog, state)
                .map_err(|error| error.to_string())
        })
        .transpose()
}

pub(super) fn rejected_command(reason: String) -> Vec<GameEvent> {
    vec![GameEvent::CommandRejected { reason }]
}

/// Rolls a generic request and turns it into the common dice event.
pub(super) fn roll_request(request: &DiceRollRequest, rng: &mut ChaCha8Rng) -> Vec<GameEvent> {
    roll_dice(rng, request).map_or_else(
        || {
            vec![GameEvent::CommandRejected {
                reason: "that dice request is invalid".to_owned(),
            }]
        },
        |roll| {
            vec![GameEvent::DiceRolled {
                roll: Box::new(roll),
            }]
        },
    )
}
