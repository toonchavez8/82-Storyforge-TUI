//! Replays maneuvers events.

use super::super::super::{
    CombatAction, CombatCondition, CombatTarget, GameEvent, apply_exhaustion_roll_mode,
    bonus_condition_removal_event, calm_beast_feature, clear_harm_bound_conditions,
    condition_action_removal_event, condition_escape_event, condition_prevents_actions,
    conditions_after_companion_harm, conditions_after_player_harm, derive_current_character,
    disarm_action_available, exhaustion_effects_for_target, grapple_action_available,
    grapple_condition_definition, grapple_pin_definition, grapple_pin_snapshot,
    grappled_condition_snapshot, martial_disarm_available, martial_pin_available,
    martial_takedown_available, opponent_strength_or_dexterity_check,
    reconcile_temporary_exhaustion, trigger_was_observed,
};
use super::super::rng_from_state;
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
    let inventory_rules = context.inventory_rules;
    let ruleset_catalog = context.ruleset_catalog;
    match event {
        GameEvent::CombatGrappleResolved {
            player_total,
            opponent_total,
            opponent_ability,
            success,
            previous_conditions,
            current_conditions,
        } => {
            let expected = state.combat.as_ref().and_then(|combat| {
                let action = events[..event_index]
                    .iter()
                    .rev()
                    .find_map(|prior| match prior {
                        GameEvent::CombatActionDeclared { action } => Some(*action),
                        _ => None,
                    })
                    .or_else(|| {
                        state.event_log.iter().rev().find_map(|prior| match prior {
                            GameEvent::CombatActionDeclared { action } => Some(*action),
                            _ => None,
                        })
                    });
                let available = match action {
                    Some(CombatAction::Grapple | CombatAction::MartialGrapple) => {
                        grapple_action_available(state, ruleset_catalog)
                    }
                    Some(CombatAction::MartialPin) => martial_pin_available(state, ruleset_catalog),
                    Some(CombatAction::MartialTakedown) => {
                        martial_takedown_available(state, ruleset_catalog)
                    }
                    _ => false,
                };
                let expected_defense =
                    opponent_strength_or_dexterity_check(&combat.setup, ruleset_catalog);
                let definition = grapple_condition_definition(ruleset_catalog);
                if !available
                    || previous_conditions != &combat.conditions
                    || expected_defense.is_none_or(|(ability, _)| ability != opponent_ability)
                    || *success != (*player_total > *opponent_total)
                {
                    return None;
                }
                let mut expected = if action == Some(CombatAction::MartialTakedown) {
                    Some(previous_conditions.clone())
                } else if *success && action == Some(CombatAction::MartialPin) {
                    Some(grapple_pin_snapshot(
                        previous_conditions,
                        grapple_pin_definition(ruleset_catalog)?,
                    ))
                } else if *success {
                    let definition = definition?;
                    Some(grappled_condition_snapshot(previous_conditions, definition))
                } else {
                    Some(previous_conditions.clone())
                }?;
                if *success && action != Some(CombatAction::MartialTakedown) {
                    clear_harm_bound_conditions(
                        &mut expected,
                        ruleset_catalog,
                        CombatTarget::Enemy,
                        None,
                    );
                }
                Some(expected)
            });
            if let Some(expected) = expected
                && expected == *current_conditions
                && let Some(combat) = state.combat.as_mut()
            {
                combat.conditions.clone_from(current_conditions);
            }
        }
        GameEvent::CombatBeastCalmed {
            target,
            feature,
            resource,
            previous_resource,
            current_resource,
            dc,
            success,
            roll,
            previous_conditions,
            current_conditions,
        } => {
            let valid = calm_beast_feature(state, ruleset_catalog, *target).is_some_and(
                |(active, tracked, _, difficulty, condition)| {
                    active == feature
                        && tracked == resource
                        && difficulty == *dc
                        && *success == (roll.total >= i16::from(*dc))
                        && state.combat.as_ref().is_some_and(|combat| {
                            let mut expected = combat.conditions.clone();
                            if *success {
                                expected.push(CombatCondition {
                                    appearance_description: None,
                                    target: *target,
                                    condition: condition.clone(),
                                    source_spell: None,
                                    source_spell_level: None,
                                    concentration_slot_level: None,
                                    rounds_remaining: u16::MAX,
                                    ends_on_save: None,
                                    save_timing: crate::ConditionSaveTiming::default(),
                                    save_dc: None,
                                    pending_damage: None,
                                    sustained_cast: None,
                                });
                            }
                            combat.conditions == *previous_conditions
                                && expected == *current_conditions
                        })
                },
            ) && derive_current_character(state, ruleset_catalog)
                .ok()
                .flatten()
                .and_then(|derived| derived.resources.get(resource).copied())
                == Some(*previous_resource)
                && current_resource.current == previous_resource.current.saturating_sub(1)
                && current_resource.maximum == previous_resource.maximum;
            if valid
                && let Some(character) = state.character.as_mut()
                && let Some(combat) = state.combat.as_mut()
            {
                character
                    .resources
                    .insert(resource.clone(), *current_resource);
                combat.conditions.clone_from(current_conditions);
            }
        }
        GameEvent::CombatCharmResolved {
            resource,
            previous_resource,
            current_resource,
            previous_conditions,
            current_conditions,
            ..
        } => {
            let resource_before = derive_current_character(state, ruleset_catalog)
                .ok()
                .flatten()
                .and_then(|derived| derived.resources.get(resource).copied());
            let resource_after = crate::CharacterResource {
                current: previous_resource.current.saturating_sub(1),
                maximum: previous_resource.maximum,
            };
            let valid = state
                .combat
                .as_ref()
                .is_some_and(|combat| &combat.conditions == previous_conditions)
                && resource_before == Some(*previous_resource)
                && *current_resource == resource_after;
            if valid
                && let Some(character) = state.character.as_mut()
                && let Some(combat) = state.combat.as_mut()
            {
                character
                    .resources
                    .insert(resource.clone(), *current_resource);
                combat.conditions.clone_from(current_conditions);
            }
        }
        GameEvent::CombatConditionsEndedByDamage {
            previous_conditions,
            current_conditions,
        } => {
            let action_start = events[..event_index]
                .iter()
                .rposition(|candidate| matches!(candidate, GameEvent::CombatActionDeclared { .. }))
                .unwrap_or_default();
            let damaged_targets = events[action_start..event_index]
                .iter()
                .filter_map(|candidate| match candidate {
                    GameEvent::CombatDamageApplied { target, amount, .. }
                        if *amount > 0
                            && matches!(
                                target,
                                CombatTarget::Enemy | CombatTarget::AdditionalOpponent(_)
                            ) =>
                    {
                        Some(*target)
                    }
                    _ => None,
                })
                .collect::<Vec<_>>();
            let damage_happened = event_index > 0
                && matches!(
                    events.get(event_index - 1),
                    Some(GameEvent::CombatDamageApplied { target, amount, .. })
                        if *amount > 0
                            && matches!(target, CombatTarget::Enemy | CombatTarget::AdditionalOpponent(_))
                );
            let expected = state.combat.as_ref().and_then(|combat| {
                (damage_happened
                    && !damaged_targets.is_empty()
                    && combat.conditions == *previous_conditions)
                    .then(|| {
                        damaged_targets.iter().fold(
                            previous_conditions.clone(),
                            |conditions, target| {
                                conditions_after_player_harm(
                                    &conditions,
                                    ruleset_catalog,
                                    &combat.setup,
                                    *target,
                                )
                            },
                        )
                    })
            });
            if expected.as_ref() == Some(current_conditions)
                && let Some(combat) = state.combat.as_mut()
            {
                combat.conditions.clone_from(current_conditions);
            }
        }
        GameEvent::CombatConditionsEndedByCompanionDamage {
            companion,
            target,
            damage,
            previous_conditions,
            current_conditions,
        } => {
            let valid_actor = state
                .companions
                .records
                .get(companion)
                .is_some_and(|record| record.status == crate::CompanionStatus::Active)
                && state.companions.acted.contains(companion);
            let expected = state.combat.as_ref().and_then(|combat| {
                (valid_actor && *damage > 0 && combat.conditions == *previous_conditions).then(
                    || {
                        conditions_after_companion_harm(
                            previous_conditions,
                            ruleset_catalog,
                            &combat.setup,
                            *target,
                        )
                    },
                )
            });
            if expected.as_ref().is_some_and(|conditions| {
                conditions != previous_conditions && conditions == current_conditions
            }) && let Some(combat) = state.combat.as_mut()
            {
                combat.conditions.clone_from(current_conditions);
            }
        }
        GameEvent::TimedConditionEndedByTrigger {
            condition,
            trigger,
            cause,
        } => {
            let configured = ruleset_catalog.items.iter().any(|item| {
                item.use_effects.values().any(|effect| {
                    effect
                        .timed_condition
                        .as_ref()
                        .and_then(|timed| timed.temporary_indifference_condition.as_ref())
                        == Some(condition)
                })
            });
            if configured
                && trigger_was_observed(
                    std::slice::from_ref(cause.as_ref()),
                    *trigger,
                    cause.as_ref(),
                )
            {
                if let Some(combat) = state.combat.as_mut() {
                    combat.conditions.retain(|active| {
                        active.target != CombatTarget::Player || active.condition != *condition
                    });
                } else if let Some(world) = state.world.as_mut() {
                    world.timed_conditions.retain(|active| {
                        active.target != CombatTarget::Player || active.condition != *condition
                    });
                }
            }
        }
        GameEvent::CombatDisarmResolved {
            object,
            player_total,
            opponent_total,
            opponent_ability,
            opponent_mode,
            success,
            previous_held_objects,
            current_held_objects,
            previous_dropped_objects,
            current_dropped_objects,
        } => {
            let action = events[..event_index]
                .iter()
                .rev()
                .find_map(|prior| match prior {
                    GameEvent::CombatActionDeclared { action } => Some(*action),
                    _ => None,
                });
            let expected = state.combat.as_ref().and_then(|combat| {
                let (object_index, martial_take) = match action? {
                    CombatAction::Disarm { object_index } => (object_index, None),
                    CombatAction::MartialDisarm { object_index, take } => {
                        (object_index, Some(take))
                    }
                    _ => return None,
                };
                let index = usize::from(object_index);
                let held_object = combat.enemy_held_objects.get(index)?;
                let (defense_ability, _) =
                    opponent_strength_or_dexterity_check(&combat.setup, ruleset_catalog)?;
                let base_defense_mode = if held_object
                    .disarm_advantage_expires_after_round
                    .is_some_and(|expires_after_round| combat.round < expires_after_round)
                {
                    crate::RollMode::Advantage
                } else {
                    crate::RollMode::Normal
                };
                let exhaustion =
                    exhaustion_effects_for_target(state, ruleset_catalog, CombatTarget::Enemy);
                let defense_mode = apply_exhaustion_roll_mode(base_defense_mode, exhaustion, true);
                let available = martial_take.map_or_else(
                    || disarm_action_available(state, ruleset_catalog, object_index),
                    |take| {
                        martial_disarm_available(
                            state,
                            ruleset_catalog,
                            inventory_rules,
                            object_index,
                            take,
                        )
                    },
                );
                if !available
                    || held_object != object
                    || opponent_ability != defense_ability
                    || *opponent_mode != defense_mode
                    || previous_held_objects != &combat.enemy_held_objects
                    || previous_dropped_objects != &combat.dropped_objects
                    || *success != (*player_total > *opponent_total)
                {
                    return None;
                }
                let mut held = previous_held_objects.clone();
                let mut dropped = previous_dropped_objects.clone();
                if *success {
                    held.remove(index);
                    dropped.push(crate::DroppedDuelObject {
                        object: object.clone(),
                        distance_from_enemy_feet: 0,
                        direction: crate::DuelObjectDirection::AtFeet,
                        blocked_by_opaque_covering: false,
                        player_item: None,
                    });
                }
                Some((held, dropped))
            });
            if expected.as_ref()
                == Some(&(
                    current_held_objects.clone(),
                    current_dropped_objects.clone(),
                ))
                && let Some(combat) = state.combat.as_mut()
            {
                combat.enemy_held_objects.clone_from(current_held_objects);
                combat.dropped_objects.clone_from(current_dropped_objects);
            }
        }
        GameEvent::GrappleEscapeContestResolved {
            condition, success, ..
        } => {
            let mut rng = rng_from_state(state);
            let valid = state.combat.as_ref().is_some_and(|combat| {
                !condition_prevents_actions(combat, CombatTarget::Enemy, ruleset_catalog)
                    && condition_escape_event(state, combat, ruleset_catalog, &mut rng)
                        .is_ok_and(|expected| expected.as_ref() == Some(event))
            });
            if valid
                && *success
                && let Some(combat) = state.combat.as_mut()
            {
                combat.conditions.retain(|active| {
                    active.target != CombatTarget::Enemy || active.condition != *condition
                });
            }
        }
        GameEvent::CombatConditionEscapeResolved {
            condition,
            success: true,
            ..
        } => {
            let mut rng = rng_from_state(state);
            if let Some(combat) = state.combat.as_ref()
                && !condition_prevents_actions(combat, CombatTarget::Enemy, ruleset_catalog)
                && condition_escape_event(state, combat, ruleset_catalog, &mut rng)
                    .is_ok_and(|expected| expected.as_ref() == Some(event))
                && let Some(combat) = state.combat.as_mut()
            {
                combat.conditions.retain(|active| {
                    active.target != CombatTarget::Enemy || active.condition != *condition
                });
            }
        }
        GameEvent::CombatConditionRemovedByAction {
            target,
            condition,
            remaining_conditions,
            ..
        } => {
            let expected = state.combat.as_ref().and_then(|combat| match target {
                CombatTarget::Enemy => condition_action_removal_event(
                    combat,
                    ruleset_catalog,
                    CombatTarget::Enemy,
                    None,
                ),
                CombatTarget::AdditionalOpponent(_) => {
                    condition_action_removal_event(combat, ruleset_catalog, *target, None)
                }
                CombatTarget::Ally(_) => None,
                CombatTarget::Player
                    if matches!(
                        events.first(),
                        Some(GameEvent::CombatActionDeclared {
                            action: CombatAction::RemoveActionRemovableCondition { .. }
                        })
                    ) =>
                {
                    condition_action_removal_event(
                        combat,
                        ruleset_catalog,
                        CombatTarget::Player,
                        Some(condition),
                    )
                }
                CombatTarget::Player => match events.first() {
                    Some(GameEvent::CombatActionDeclared {
                        action: CombatAction::DismissBonusCondition { condition_index },
                    }) => bonus_condition_removal_event(combat, ruleset_catalog, *condition_index),
                    _ => None,
                },
            });
            if expected.is_some_and(|expected| expected == *event)
                && let Some(combat) = state.combat.as_mut()
            {
                combat.conditions.clone_from(remaining_conditions);
                if matches!(
                    events.first(),
                    Some(GameEvent::CombatActionDeclared {
                        action: CombatAction::DismissBonusCondition { .. }
                    })
                ) {
                    combat.bonus_action_used = true;
                }
                reconcile_temporary_exhaustion(combat);
            }
        }
        GameEvent::CombatConditionEscapeResolved { success: false, .. } => {}

        _ => unreachable!("event routed to the wrong replay handler"),
    }
    ReplayStep::Applied
}
