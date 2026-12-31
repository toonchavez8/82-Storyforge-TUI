//! Replays condition saves events.

use super::super::super::{
    CombatActor, CombatTarget, GameEvent, combat_conditions, condition_spell_save_mode,
    consume_saving_throw_penalty, project_condition_change, reconcile_temporary_exhaustion,
    set_target_hit_points, spell_save_dc, stabilization_check_event_is_valid,
    target_saving_throw_state, target_saving_throw_state_with_conditions, validate_attack_roll,
    validate_saving_throw_penalty_roll,
};
use super::{ReplayContext, ReplayStep};

#[expect(
    clippy::too_many_lines,
    reason = "keeps related event validation and state updates together"
)]
pub(super) fn apply(
    context: &mut ReplayContext<'_>,
    event_index: usize,
    event: &GameEvent,
) -> ReplayStep {
    let state = &mut *context.state;
    let events = context.events;
    let ruleset_catalog = context.ruleset_catalog;
    match event {
        GameEvent::CombatConditionSaveResolved {
            target,
            condition,
            roll,
            dc,
            timing,
            penalty_condition: penalty_condition_snapshot,
            penalty_roll,
            success,
        } => {
            let active = state.combat.as_ref().and_then(|combat| {
                combat.conditions.iter().find(|active| {
                    active.target == *target
                        && active.condition == *condition
                        && active.save_dc == Some(*dc)
                        && active.save_timing == *timing
                })
            });
            let Some(active) = active else {
                return ReplayStep::SkipCleanup;
            };
            let Some(ability) = active.ends_on_save.as_ref() else {
                return ReplayStep::SkipCleanup;
            };
            let Ok((base_modifier, auto_failed)) =
                target_saving_throw_state(state, ruleset_catalog, *target, ability)
            else {
                return ReplayStep::SkipCleanup;
            };
            let Ok((penalty_condition, penalty_total)) = validate_saving_throw_penalty_roll(
                combat_conditions(state),
                ruleset_catalog,
                *target,
                penalty_roll.as_deref(),
            ) else {
                return ReplayStep::SkipCleanup;
            };
            if penalty_condition.as_ref() != penalty_condition_snapshot.as_ref() {
                return ReplayStep::SkipCleanup;
            }
            let Some(modifier) = base_modifier.checked_sub(penalty_total) else {
                return ReplayStep::SkipCleanup;
            };
            let mode = condition_spell_save_mode(
                state,
                combat_conditions(state),
                ruleset_catalog,
                active,
                ability,
                false,
            );
            let foresight_roll = event_index
                .checked_sub(1)
                .and_then(|index| events.get(index))
                .is_some_and(|event| {
                    matches!(event, GameEvent::ForesightCombatRollUsed { roll: used, .. } if used == roll)
                });
            let replay_mode = if foresight_roll {
                crate::RollMode::Normal
            } else {
                mode
            };
            if (foresight_roll
                && state
                    .combat
                    .as_ref()
                    .is_none_or(|combat| combat.foresight_used_round != Some(combat.round)))
                || validate_attack_roll(roll, modifier, replay_mode).is_err()
                || ((!auto_failed && roll.total >= i16::from(*dc)) != *success)
            {
                return ReplayStep::SkipCleanup;
            }
            if let Some(penalty_condition) = penalty_condition {
                consume_saving_throw_penalty(state, *target, &penalty_condition);
            }
            if let Some(combat) = state.combat.as_mut()
                && combat
                    .pending_additional_opponent_condition_foresight
                    .as_ref()
                    .is_some_and(|pending| {
                        *target == CombatTarget::AdditionalOpponent(pending.attacker)
                            && pending.condition == *condition
                            && pending.timing == *timing
                            && pending.movement_trigger.is_none()
                    })
            {
                combat.pending_additional_opponent_condition_foresight = None;
            }
            if *success && let Some(combat) = state.combat.as_mut() {
                combat
                    .conditions
                    .retain(|active| active.target != *target || active.condition != *condition);
                reconcile_temporary_exhaustion(combat);
            }
        }
        GameEvent::CombatConditionMovementSaveResolved {
            target,
            condition,
            roll,
            dc,
            penalty_condition: penalty_condition_snapshot,
            penalty_roll,
            success,
        } => {
            let moved = match target {
                CombatTarget::Player => {
                    movement_event_before(events, event_index, CombatActor::Player)
                }
                CombatTarget::Enemy => {
                    movement_event_before(events, event_index, CombatActor::Enemy)
                }
                CombatTarget::AdditionalOpponent(id) => {
                    additional_opponent_movement_before(events, event_index, *id)
                        || state.combat.as_ref().is_some_and(|combat| {
                            combat.movement_condition_opponent == Some(*id)
                                || combat
                                    .pending_additional_opponent_condition_foresight
                                    .as_ref()
                                    .is_some_and(|pending| {
                                        pending.attacker == *id
                                            && pending.movement_trigger.is_some()
                                    })
                        })
                }
                CombatTarget::Ally(_) => false,
            };
            let active = state.combat.as_ref().and_then(|combat| {
                combat
                    .conditions
                    .iter()
                    .find(|active| {
                        active.target == *target
                            && active.condition == *condition
                            && active.rounds_remaining > 0
                    })
                    .cloned()
            });
            let trigger = ruleset_catalog
                .conditions
                .iter()
                .find(|definition| definition.id == *condition)
                .and_then(|definition| definition.movement_trigger.clone());
            let (Some(active), Some(trigger)) = (active, trigger) else {
                return ReplayStep::SkipCleanup;
            };
            let expected_dc = match active.save_dc {
                Some(saved_dc) => saved_dc,
                None => match spell_save_dc(state, ruleset_catalog) {
                    Ok(current_dc) => current_dc,
                    Err(_) => return ReplayStep::SkipCleanup,
                },
            };
            if !moved || expected_dc != *dc {
                return ReplayStep::SkipCleanup;
            }
            let conditions = combat_conditions(state).to_vec();
            let Ok((base_modifier, auto_failed)) = target_saving_throw_state_with_conditions(
                state,
                ruleset_catalog,
                *target,
                &trigger.ability,
                &conditions,
            ) else {
                return ReplayStep::SkipCleanup;
            };
            let Ok((penalty_condition, penalty_total)) = validate_saving_throw_penalty_roll(
                &conditions,
                ruleset_catalog,
                *target,
                penalty_roll.as_deref(),
            ) else {
                return ReplayStep::SkipCleanup;
            };
            if penalty_condition.as_ref() != penalty_condition_snapshot.as_ref() {
                return ReplayStep::SkipCleanup;
            }
            let Some(modifier) = base_modifier.checked_sub(penalty_total) else {
                return ReplayStep::SkipCleanup;
            };
            let mode = condition_spell_save_mode(
                state,
                &conditions,
                ruleset_catalog,
                &active,
                &trigger.ability,
                true,
            );
            if validate_attack_roll(roll, modifier, mode).is_err()
                || ((!auto_failed && roll.total >= i16::from(*dc)) != *success)
            {
                let stored_forsight_roll = event_index
                    .checked_sub(1)
                    .and_then(|index| events.get(index))
                    .is_some_and(|event| {
                        matches!(event, GameEvent::ForesightCombatRollUsed { roll: used, .. } if used == roll)
                    });
                if !stored_forsight_roll
                    || validate_attack_roll(roll, modifier, crate::RollMode::Normal).is_err()
                    || state
                        .combat
                        .as_ref()
                        .is_none_or(|combat| combat.foresight_used_round != Some(combat.round))
                {
                    return ReplayStep::SkipCleanup;
                }
            }
            if let Some(penalty_condition) = penalty_condition {
                consume_saving_throw_penalty(state, *target, &penalty_condition);
            }
            if let Some(combat) = state.combat.as_mut() {
                if combat
                    .pending_additional_opponent_condition_foresight
                    .as_ref()
                    .is_some_and(|pending| {
                        *target == CombatTarget::AdditionalOpponent(pending.attacker)
                            && pending.condition == *condition
                            && pending.movement_trigger.as_ref() == Some(&trigger)
                    })
                {
                    combat.pending_additional_opponent_condition_foresight = None;
                }
                if let Some(active_condition) = combat
                    .conditions
                    .iter_mut()
                    .find(|active| active.target == *target && active.condition == *condition)
                {
                    active_condition.save_dc = Some(*dc);
                }
                if !success {
                    combat.conditions = project_condition_change(
                        &combat.conditions,
                        *target,
                        &trigger.condition_on_failure,
                        Some(trigger.condition_rounds),
                        None,
                        crate::ConditionSaveTiming::EndOfTurn,
                        None,
                        None,
                    );
                }
            }
        }
        GameEvent::CombatStabilizationCheckResolved {
            current_hit_points, ..
        } => {
            if stabilization_check_event_is_valid(
                state,
                &events[..event_index],
                ruleset_catalog,
                event,
            ) {
                let _ = set_target_hit_points(state, CombatTarget::Enemy, *current_hit_points);
            }
        }

        _ => unreachable!("event routed to the wrong replay handler"),
    }
    ReplayStep::Applied
}

fn movement_event_before(events: &[GameEvent], event_index: usize, actor: CombatActor) -> bool {
    events[..event_index]
        .iter()
        .rev()
        .find_map(|prior| match prior {
            GameEvent::CombatMoved {
                actor: moved_actor,
                previous_distance_feet,
                current_distance_feet,
                ..
            } => Some(*moved_actor == actor && previous_distance_feet != current_distance_feet),
            _ => None,
        })
        == Some(true)
}

fn additional_opponent_movement_before(
    events: &[GameEvent],
    event_index: usize,
    opponent: crate::OpponentId,
) -> bool {
    events[..event_index]
        .iter()
        .rev()
        .find_map(|prior| match prior {
            GameEvent::CombatOpponentMoved {
                opponent: moved_opponent,
                previous_position_feet,
                current_position_feet,
            } => {
                Some(*moved_opponent == opponent && previous_position_feet != current_position_feet)
            }
            _ => None,
        })
        == Some(true)
}
