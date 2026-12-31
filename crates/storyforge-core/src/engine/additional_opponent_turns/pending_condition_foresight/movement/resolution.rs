//! Validate and roll a pending movement-triggered save.

use super::super::super::super::{
    ChaCha8Rng, CombatTarget, GameEvent, GameState, RulesetCatalog, foresight_combat,
    foresight_pool_size, player_has_condition_tag, rejected_command, roll_attack_with_mode,
};
use super::{MovementSaveResolution, continuation::resume_after_movement_save};
use crate::{ConditionDefinition, PendingAdditionalOpponentConditionForesight};

pub(in crate::engine::additional_opponent_turns::pending_condition_foresight) fn resolve_pending_movement_condition_foresight(
    state: &GameState,
    roll_index: Option<usize>,
    ruleset: &RulesetCatalog,
    rng: &mut ChaCha8Rng,
) -> Vec<GameEvent> {
    let Some(combat) = state.combat.as_ref() else {
        return rejected_command("there is no pending added-opponent movement save".into());
    };
    let Some(pending) = combat
        .pending_additional_opponent_condition_foresight
        .as_ref()
    else {
        return rejected_command("there is no pending added-opponent movement save".into());
    };
    let Some(trigger) = pending.movement_trigger.as_ref() else {
        return rejected_command("the pending condition save has no movement trigger".into());
    };
    let condition_definition =
        match validate_pending_movement_save(state, pending, roll_index, ruleset) {
            Ok(definition) => definition,
            Err(reason) => return rejected_command(reason.into()),
        };
    let (events, success) = match movement_save_resolution_events(
        state,
        pending,
        condition_definition,
        roll_index,
        ruleset,
        rng,
    ) {
        Ok(resolution) => resolution,
        Err(reason) => return rejected_command(reason),
    };
    resume_after_movement_save(MovementSaveResolution {
        state,
        events,
        success,
        pending,
        trigger,
        condition_definition,
        ruleset,
        rng,
    })
}

fn validate_pending_movement_save<'a>(
    state: &GameState,
    pending: &PendingAdditionalOpponentConditionForesight,
    roll_index: Option<usize>,
    ruleset: &'a RulesetCatalog,
) -> Result<&'a ConditionDefinition, &'static str> {
    let Some(combat) = state.combat.as_ref() else {
        return Err("there is no pending added-opponent movement save");
    };
    let Some(definition) = combat
        .setup
        .additional_opponents
        .iter()
        .find(|definition| definition.id == pending.attacker)
    else {
        return Err("the pending movement save has no encounter opponent");
    };
    let Some(condition_definition) = ruleset
        .conditions
        .iter()
        .find(|condition| condition.id == pending.condition)
    else {
        return Err("the pending movement save condition is unavailable");
    };
    let Some(trigger) = pending.movement_trigger.as_ref() else {
        return Err("the pending condition save has no movement trigger");
    };
    let condition_is_current = combat.conditions.iter().any(|active| {
        active.target == CombatTarget::AdditionalOpponent(pending.attacker)
            && active.condition == pending.condition
            && active.rounds_remaining > 0
    });
    if condition_definition.movement_trigger.as_ref() != Some(trigger)
        || trigger.ability != pending.ability
        || !condition_is_current
    {
        return Err("the pending movement save no longer matches its condition");
    }
    if roll_index.is_some()
        && (!definition.targeting.visible
            || player_has_condition_tag(combat, ruleset, crate::ConditionTag::Blinded)
            || combat.area_blocks_sight_between(
                CombatTarget::Player,
                CombatTarget::AdditionalOpponent(pending.attacker),
            )
            || foresight_pool_size(state, ruleset).is_none()
            || combat.foresight_used_round == Some(combat.round))
    {
        return Err("Foresight is unavailable for this movement save");
    }
    Ok(condition_definition)
}

fn movement_save_resolution_events(
    state: &GameState,
    pending: &PendingAdditionalOpponentConditionForesight,
    condition_definition: &ConditionDefinition,
    roll_index: Option<usize>,
    ruleset: &RulesetCatalog,
    rng: &mut ChaCha8Rng,
) -> Result<(Vec<GameEvent>, bool), String> {
    let stored_value = match roll_index {
        Some(index) => *state
            .foresight_rolls
            .get(index)
            .ok_or_else(|| "that Foresight roll is unavailable".to_owned())?,
        None => 0,
    };
    let ability_name = ruleset
        .abilities
        .iter()
        .find(|ability| ability.id == pending.ability)
        .map_or(pending.ability.as_str(), |ability| ability.title.as_str());
    let label = format!(
        "{}: {ability_name} movement save",
        condition_definition.title
    );
    let roll = if let Some(index) = roll_index {
        let Some((roll, _)) = foresight_combat::roll(
            rng,
            &label,
            pending.modifier,
            pending.mode,
            Some((index, stored_value)),
        ) else {
            return Err("the selected Foresight roll could not replace this save".into());
        };
        roll
    } else {
        let Some(roll) = roll_attack_with_mode(rng, &label, pending.modifier, pending.mode) else {
            return Err("the movement-triggered save could not be rolled".into());
        };
        roll
    };
    let success = !pending.auto_failed && roll.total >= i16::from(pending.dc);
    let mut events = Vec::with_capacity(4);
    if let Some(index) = roll_index {
        events.push(GameEvent::ForesightAdditionalOpponentConditionSaveChosen {
            attacker: pending.attacker,
            roll_index: index,
        });
        events.push(GameEvent::ForesightCombatRollUsed {
            index,
            roll: Box::new(roll.clone()),
        });
    } else {
        events.push(GameEvent::CombatReactionDeclined);
        events.push(GameEvent::DiceRolled {
            roll: Box::new(roll.clone()),
        });
    }
    events.push(GameEvent::CombatConditionMovementSaveResolved {
        target: CombatTarget::AdditionalOpponent(pending.attacker),
        condition: pending.condition.clone(),
        roll: Box::new(roll),
        dc: pending.dc,
        penalty_condition: pending.penalty_condition.clone(),
        penalty_roll: pending.penalty_roll.clone(),
        success,
    });
    Ok((events, success))
}
