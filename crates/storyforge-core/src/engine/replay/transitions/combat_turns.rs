//! Replays combat turns events.

use super::super::super::{
    CombatAction, CombatActor, CombatTarget, GameEvent, active_dedications,
    can_observe_duel_opponent, clear_sustaining_effects, condition_can_live_in_world,
    condition_has_tag, decrement_timed_conditions, duel_observation_seconds, duel_stand_cost,
    enemy_duel_move, enemy_zone_move, exposed_flame_conditions_in_dousing_areas,
    opening_surprise_skipped, player_duel_move, player_duel_speed, reconcile_temporary_exhaustion,
    tactical_shift_movement_spent,
};
use super::{ReplayContext, ReplayStep, combat_movement::refresh_additional_opponent_distances};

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
        GameEvent::ConcentrationReleased => {
            if matches!(
                events.first(),
                Some(GameEvent::CombatActionDeclared {
                    action: CombatAction::ReleaseConcentration
                })
            ) && let Some(combat) = state.combat.as_mut()
            {
                clear_sustaining_effects(combat, ruleset_catalog);
            }
        }
        GameEvent::DedicationMaintained { spells } => {
            if matches!(
                events.first(),
                Some(GameEvent::CombatActionDeclared {
                    action: CombatAction::MaintainDedication
                })
            ) && let Some(combat) = state.combat.as_mut()
                && combat.dedication_upkeep_due
                && active_dedications(combat, ruleset_catalog) == *spells
            {
                // A maintained Aguamenti cone also douses tagged flames that
                // entered its coverage after the area was first created.
                let doused_flames =
                    exposed_flame_conditions_in_dousing_areas(combat, ruleset_catalog);
                combat
                    .conditions
                    .retain(|condition| !doused_flames.contains(condition));
                combat.dedication_upkeep_due = false;
            }
        }
        GameEvent::DedicationEnded { spells } => {
            let non_maintenance_action = matches!(
                events.first(),
                Some(GameEvent::CombatActionDeclared { action })
                    if !matches!(
                        action,
                        CombatAction::MaintainDedication
                            | CombatAction::ReleaseConcentration
                            | CombatAction::DismissSummon { .. }
                            | CombatAction::MoveCloser
                            | CombatAction::MoveAway
                            | CombatAction::MoveThroughOpponent
                    )
            );
            if non_maintenance_action
                && let Some(combat) = state.combat.as_mut()
                && combat.dedication_upkeep_due
                && active_dedications(combat, ruleset_catalog) == *spells
            {
                combat.conditions.retain(|condition| {
                    condition
                        .source_spell
                        .as_ref()
                        .is_none_or(|spell| !spells.contains(spell))
                });
                combat
                    .areas
                    .retain(|area| !spells.contains(&area.source_spell));
                reconcile_temporary_exhaustion(combat);
                combat.dedication_upkeep_due = false;
            }
        }
        GameEvent::CombatMoved {
            actor,
            previous_distance_feet,
            current_distance_feet,
            movement_spent_feet,
            ..
        } => {
            let crossing = matches!(
                events.first(),
                Some(GameEvent::CombatActionDeclared {
                    action: CombatAction::MoveThroughOpponent,
                })
            );
            let expected = match (actor, events.first()) {
                (CombatActor::Player, Some(GameEvent::CombatActionDeclared { action })) => {
                    player_duel_move(state, ruleset_catalog, *action).ok()
                }
                (CombatActor::Enemy, first)
                    if matches!(
                        first,
                        Some(
                            GameEvent::CombatActionDeclared { .. }
                                | GameEvent::ForesightSpellCastChosen { .. }
                                | GameEvent::ForesightAdjustedSpellCastChosen { .. }
                                | GameEvent::ForesightCombatActionChosen { .. }
                                | GameEvent::ForesightOpponentCheckChosen { .. }
                                | GameEvent::TargetedSpellCast(_)
                        )
                    ) || opening_surprise_skipped(
                        &events[..event_index],
                        state,
                        ruleset_catalog,
                    ) =>
                {
                    state.combat.as_ref().and_then(|combat| {
                        let zone =
                            events[..event_index]
                                .iter()
                                .rev()
                                .find_map(|prior| match prior {
                                    GameEvent::CombatAiDecision { decision } => {
                                        match &decision.scores.get(decision.winning_index)?.action {
                                            crate::AiAction::MoveToZone(zone) => Some(zone),
                                            _ => None,
                                        }
                                    }
                                    _ => None,
                                });
                        if let Some(zone) = zone {
                            enemy_zone_move(state, combat, ruleset_catalog, zone)
                        } else {
                            enemy_duel_move(state, combat, ruleset_catalog)
                        }
                    })
                }
                _ => None,
            };
            let legacy_spent = expected.map(|change| change.legacy_movement_spent_feet);
            if (!crossing || movement_spent_feet.is_some())
                && expected.is_some_and(|change| change.matches_event(*actor, event))
                && let Some(combat) = state.combat.as_mut()
                && let Some(opponent) = combat.setup.opponent.as_mut()
            {
                opponent.distance_feet = *current_distance_feet;
                if let Some(field) = combat.battlefield.as_mut() {
                    if crossing {
                        field.player_crossed_opponent(*current_distance_feet);
                    } else {
                        field.duel_moved(*actor, *previous_distance_feet, *current_distance_feet);
                    }
                }
                if *actor == CombatActor::Player {
                    for area in &mut combat.areas {
                        if crossing {
                            area.follow_player_crossing(
                                *previous_distance_feet,
                                *current_distance_feet,
                            );
                        } else {
                            area.follow_player_distance_change(
                                *previous_distance_feet,
                                *current_distance_feet,
                            );
                        }
                    }
                    let spent = movement_spent_feet.or(legacy_spent).unwrap_or_default();
                    let speed = legacy_spent.unwrap_or_default();
                    let tactical_shift_spent = tactical_shift_movement_spent(combat, speed, spent);
                    combat.player_movement_spent_feet =
                        combat.player_movement_spent_feet.saturating_add(spent);
                    combat.tactical_shift_movement_remaining_feet = combat
                        .tactical_shift_movement_remaining_feet
                        .saturating_sub(tactical_shift_spent);
                    combat.player_movement_used = movement_spent_feet.is_none()
                        || legacy_spent
                            .is_some_and(|speed| combat.player_movement_spent_feet >= speed);
                }
                refresh_additional_opponent_distances(combat);
            }
        }
        GameEvent::CombatStoodUp {
            actor,
            movement_spent_feet,
        } => {
            let expected_cost = match (actor, events.first()) {
                (
                    CombatActor::Player,
                    Some(GameEvent::CombatActionDeclared {
                        action: CombatAction::StandUp,
                    }),
                ) => state
                    .combat
                    .as_ref()
                    .and_then(|combat| duel_stand_cost(state, combat, ruleset_catalog).ok()),
                _ => None,
            };
            let speed = state
                .combat
                .as_ref()
                .and_then(|combat| player_duel_speed(state, combat, ruleset_catalog).ok());
            let tactical_shift_spent = state.combat.as_ref().map_or(0, |combat| {
                tactical_shift_movement_spent(
                    combat,
                    speed.unwrap_or_default(),
                    *movement_spent_feet,
                )
            });
            if expected_cost == Some(*movement_spent_feet)
                && let Some(combat) = state.combat.as_mut()
            {
                combat.conditions.retain(|active| {
                    active.target != CombatTarget::Player
                        || !condition_has_tag(
                            ruleset_catalog,
                            &active.condition,
                            crate::ConditionTag::Prone,
                        )
                });
                combat.player_movement_spent_feet = combat
                    .player_movement_spent_feet
                    .saturating_add(*movement_spent_feet);
                combat.tactical_shift_movement_remaining_feet = combat
                    .tactical_shift_movement_remaining_feet
                    .saturating_sub(tactical_shift_spent);
                combat.player_movement_used =
                    speed.is_some_and(|speed| combat.player_movement_spent_feet >= speed);
            }
        }
        GameEvent::CombatRoundAdvanced { round } => {
            let skipped_opening =
                opening_surprise_skipped(&events[..event_index], state, ruleset_catalog);
            let observing = duel_observation_seconds(state, ruleset_catalog).is_some()
                && can_observe_duel_opponent(state, ruleset_catalog);
            if let Some(combat) = state.combat.as_mut()
                && (combat.setup.movement.is_none()
                    || skipped_opening
                    || matches!(
                        events.first(),
                        Some(
                            GameEvent::CombatActionDeclared { .. }
                                | GameEvent::ForesightSpellCastChosen { .. }
                                | GameEvent::ForesightAdjustedSpellCastChosen { .. }
                                | GameEvent::ForesightCombatActionChosen { .. }
                                | GameEvent::ForesightOpponentCheckChosen { .. }
                                | GameEvent::TargetedSpellCast(_)
                                | GameEvent::CombatSpellCastingChecked { .. }
                                | GameEvent::CombatReactionChosen { .. }
                                | GameEvent::CombatHostileSpellDeflected(_)
                                | GameEvent::CombatConditionResisted { .. }
                                | GameEvent::CombatHazardConditionResisted { .. }
                                | GameEvent::CombatHazardConditionDeclined { .. }
                                | GameEvent::CombatReactionDeclined
                        )
                    ))
            {
                combat.observed_rounds = if observing && *round == combat.round.saturating_add(1) {
                    combat.observed_rounds.saturating_add(1).min(600)
                } else {
                    0
                };
                if *round > combat.round {
                    state.companions.acted.clear();
                }
                let elapsed = round.saturating_sub(combat.round);
                let elapsed = u16::try_from(elapsed).unwrap_or(u16::MAX);
                for condition in &mut combat.conditions {
                    if !condition_has_tag(
                        ruleset_catalog,
                        &condition.condition,
                        crate::ConditionTag::Prone,
                    ) && !condition_has_tag(
                        ruleset_catalog,
                        &condition.condition,
                        crate::ConditionTag::UntilDispelled,
                    ) && !condition_has_tag(
                        ruleset_catalog,
                        &condition.condition,
                        crate::ConditionTag::UntilHarmed,
                    ) && !condition_has_tag(
                        ruleset_catalog,
                        &condition.condition,
                        crate::ConditionTag::PersistentForm,
                    ) {
                        condition.rounds_remaining =
                            condition.rounds_remaining.saturating_sub(elapsed);
                    }
                }
                combat.conditions.retain(|condition| {
                    condition.rounds_remaining > 0
                        || condition_has_tag(
                            ruleset_catalog,
                            &condition.condition,
                            crate::ConditionTag::UntilDispelled,
                        )
                });
                for area in &mut combat.areas {
                    area.rounds_remaining = area.rounds_remaining.saturating_sub(elapsed);
                }
                combat.areas.retain(|area| area.rounds_remaining > 0);
                reconcile_temporary_exhaustion(combat);
                combat.round = *round;
                if combat
                    .pending_hostile_delayed_spell
                    .as_ref()
                    .is_some_and(|pending| pending.ready_on_round < *round)
                {
                    combat.pending_hostile_delayed_spell = None;
                }
                if combat
                    .pending_delayed_spell
                    .as_ref()
                    .is_some_and(|pending| pending.ready_on_round < *round)
                {
                    combat.pending_delayed_spell = None;
                }
                combat.dedication_upkeep_due =
                    !active_dedications(combat, ruleset_catalog).is_empty();
                combat.bonus_action_used = false;
                combat.bonus_spell_limits_action = false;
                combat.player_reaction_used = false;
                combat.player_movement_used = false;
                combat.player_movement_spent_feet = 0;
                combat.tactical_shift_movement_remaining_feet = 0;
                if let Some(world) = state.world.as_mut() {
                    decrement_timed_conditions(
                        &mut world.timed_conditions,
                        elapsed,
                        ruleset_catalog,
                    );
                }
            }
        }
        GameEvent::CombatEnded { outcome, .. } => {
            let timed_conditions = if let Some(combat) = state.combat.as_mut() {
                combat.outcome = Some(*outcome);
                combat.action_surge_phase = None;
                combat.pending_hazard_resistances.clear();
                clear_sustaining_effects(combat, ruleset_catalog);
                combat
                    .conditions
                    .iter()
                    .filter(|condition| {
                        condition.target == CombatTarget::Player
                            && condition.rounds_remaining > 0
                            && condition_can_live_in_world(ruleset_catalog, &condition.condition)
                    })
                    .cloned()
                    .collect::<Vec<_>>()
            } else {
                Vec::new()
            };
            if let Some(world) = state.world.as_mut() {
                world.timed_conditions = timed_conditions;
            }
        }

        _ => unreachable!("event routed to the wrong replay handler"),
    }
    ReplayStep::Applied
}
