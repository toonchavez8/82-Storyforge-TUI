//! Replays boss objectives events.

use super::super::super::{
    CombatAction, CombatActor, CombatTarget, GameEvent, combat_ai, combat_conditions,
    consume_saving_throw_penalty, intimidation_check_request, replayed_dice_roll_matches,
    spend_next_attack_conditions_at_target, validate_saving_throw_penalty_roll,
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
    let pending_boss_entry = &mut context.pending_boss_entry;
    let pending_attack_condition_spend = &mut context.pending_attack_condition_spend;
    match event {
        GameEvent::CombatBossPhaseChanged { previous, current } => {
            pending_boss_entry.clear();
            if let Some(combat) = state.combat.as_mut()
                && combat
                    .battlefield
                    .as_ref()
                    .and_then(|field| field.boss_phase.as_ref())
                    == previous.as_ref()
                && combat
                    .next_boss_phase(combat.enemy_hp)
                    .is_some_and(|phase| phase.id == *current)
            {
                combat.record_boss_phase(current.clone());
                let mut projected = combat.clone();
                let hp = projected.enemy_hp;
                let mut effects = Vec::new();
                crate::combat::append_boss_entry_effects(&mut effects, &mut projected, hp);
                pending_boss_entry.extend(effects);
            }
        }
        GameEvent::CombatBossHealed { .. }
        | GameEvent::CombatBossConditionCleared { .. }
        | GameEvent::CombatBossConditionApplied { .. } => {
            if pending_boss_entry.front() == Some(event)
                && let Some(combat) = state.combat.as_mut()
            {
                pending_boss_entry.pop_front();
                match event {
                    GameEvent::CombatBossHealed { current_hp, .. } => {
                        combat.enemy_hp = *current_hp;
                    }
                    GameEvent::CombatBossConditionCleared { condition, .. } => {
                        combat.conditions.retain(|active| {
                            active.target != CombatTarget::Enemy || active.condition != *condition
                        });
                    }
                    GameEvent::CombatBossConditionApplied { condition, .. } => {
                        combat.apply_boss_condition(condition);
                    }
                    _ => unreachable!(),
                }
            }
        }
        GameEvent::CombatMoraleChanged {
            previous,
            current,
            hit_points,
        } => {
            if let Some(combat) = state.combat.as_mut()
                && combat.enemy_hp == *hit_points
                && combat.next_morale(*hit_points) == Some(*current)
                && let Some(morale) = combat
                    .battlefield
                    .as_mut()
                    .and_then(|field| field.morale.as_mut())
                && morale.current == *previous
            {
                morale.current = *current;
                morale.last_hit_points = Some(*hit_points);
            }
        }
        GameEvent::CombatMoraleObjectiveLost {
            objective,
            previous,
            current,
        } => {
            if let Some(combat) = state.combat.as_mut() {
                combat.apply_morale_objective(objective, *previous, *current);
            }
        }
        GameEvent::CombatIntimidationResolved { success, morale } => {
            let valid = matches!(
                    events.first(),
                    Some(GameEvent::CombatActionDeclared {
                        action: CombatAction::Intimidate,
                    })
                ) && intimidation_check_request(state, ruleset_catalog).is_ok_and(
                    |(request, dc)| {
                        event_index.checked_sub(1).is_some_and(|roll_index| {
                            matches!(events.get(roll_index), Some(GameEvent::DiceRolled { roll } | GameEvent::ForesightCombatRollUsed { roll, .. })
                            if (roll.total >= i16::from(dc)) == *success)
                                && replayed_dice_roll_matches(
                                    state,
                                    events,
                                    roll_index,
                                    event_index,
                                    &request,
                                )
                        })
                    },
                );
            if valid && let Some(combat) = state.combat.as_mut() {
                let mut projected = combat.clone();
                if projected.apply_intimidation(*success) == Some(*morale) {
                    *combat = projected;
                }
            }
        }
        GameEvent::CombatSurrenderOffered => {
            if let Some(combat) = state.combat.as_mut()
                && let Some(threshold) = combat
                    .morale_definition()
                    .map(|definition| definition.surrender_threshold)
                && let Some(morale) = combat
                    .battlefield
                    .as_mut()
                    .and_then(|field| field.morale.as_mut())
                && morale.current <= threshold
                && morale.surrender == crate::SurrenderStatus::Unoffered
            {
                morale.surrender = crate::SurrenderStatus::Pending;
                state.selected_choice = 0;
            }
        }
        GameEvent::CombatSurrenderTermsRequested { terms } => {
            if let Some(combat) = state.combat.as_mut()
                && combat
                    .morale_definition()
                    .is_some_and(|definition| definition.terms == *terms)
                && let Some(morale) = combat
                    .battlefield
                    .as_mut()
                    .and_then(|field| field.morale.as_mut())
                && morale.surrender == crate::SurrenderStatus::Pending
            {
                morale.surrender = crate::SurrenderStatus::TermsRequested;
                state.selected_choice = 0;
            }
        }
        GameEvent::CombatSurrenderResolved { response } => {
            if let Some(morale) = state
                .combat
                .as_mut()
                .and_then(|combat| combat.battlefield.as_mut())
                .and_then(|field| field.morale.as_mut())
                && matches!(
                    morale.surrender,
                    crate::SurrenderStatus::Pending | crate::SurrenderStatus::TermsRequested
                )
            {
                match response {
                    crate::SurrenderResponse::Accept => {
                        morale.surrender = crate::SurrenderStatus::Accepted;
                    }
                    crate::SurrenderResponse::Refuse => {
                        morale.surrender = crate::SurrenderStatus::Refused;
                    }
                    crate::SurrenderResponse::DemandTerms => {}
                }
            }
        }
        GameEvent::CombatPlayerSurrenderDemanded => {
            let selected = event_index
                .checked_sub(1)
                .and_then(|index| match &events[index] {
                    GameEvent::CombatAiDecision { decision } => decision
                        .scores
                        .get(decision.winning_index)
                        .map(|score| &score.action),
                    _ => None,
                });
            let valid = selected == Some(&crate::AiAction::DemandSurrender)
                && state.combat.as_ref().is_some_and(|combat| {
                    combat_ai::demand_is_legal(&events[..event_index], state, combat)
                });
            if valid && let Some(field) = state.combat.as_mut().and_then(|c| c.battlefield.as_mut())
            {
                field.surrender_demand = Some(crate::SurrenderDemandStatus::Pending);
                state.selected_choice = 0;
            }
        }
        GameEvent::CombatPlayerSurrenderResponded { accepted } => {
            if matches!(events.first(), Some(GameEvent::CombatActionDeclared {
                    action: CombatAction::RespondToSurrenderDemand { accept },
                }) if accept == accepted)
                && let Some(field) = state.combat.as_mut().and_then(|c| c.battlefield.as_mut())
                && field.surrender_demand == Some(crate::SurrenderDemandStatus::Pending)
            {
                field.surrender_demand = Some(if *accepted {
                    crate::SurrenderDemandStatus::Accepted
                } else {
                    crate::SurrenderDemandStatus::Refused
                });
            }
        }
        GameEvent::CombatHazardActivated {
            penalty_condition,
            penalty_roll,
            ..
        } => {
            if let Ok((condition, _)) = validate_saving_throw_penalty_roll(
                combat_conditions(state),
                ruleset_catalog,
                CombatTarget::Player,
                penalty_roll.as_deref(),
            ) && condition.as_ref() == penalty_condition.as_ref()
                && let Some(condition) = condition
            {
                consume_saving_throw_penalty(state, CombatTarget::Player, &condition);
            }
        }
        GameEvent::CombatInteractableUsed { interactable } => {
            if let Some(combat) = state.combat.as_mut()
                && combat
                    .available_interactables()
                    .iter()
                    .any(|(_, item)| item.id == *interactable)
                && let Some(field) = combat.battlefield.as_mut()
            {
                field.disabled_interactables.insert(interactable.clone());
            }
        }
        GameEvent::CombatOpponentDisabledTarget { target } => {
            let selected = event_index.checked_sub(1).is_some_and(|index| {
                matches!(
                    &events[index], GameEvent::CombatAiDecision { decision }
                        if decision.scores.get(decision.winning_index).is_some_and(|score|
                            score.action == crate::AiAction::DisableTarget(target.clone()))
                )
            });
            if selected
                && state.combat.as_ref().is_some_and(|combat| {
                    combat_ai::disable_is_legal(&events[..event_index], state, combat, target)
                })
                && let Some(field) = state.combat.as_mut().and_then(|c| c.battlefield.as_mut())
            {
                field.opponent_disabled_targets.insert(target.clone());
            }
        }
        GameEvent::CombatSummonCalled { summon, ally } => {
            if let Some(combat) = state.combat.as_mut() {
                let valid = combat
                    .available_summon_calls()
                    .into_iter()
                    .find(|(_, definition)| definition.id == *summon)
                    .and_then(|(index, _)| combat.summon_call(index))
                    .is_some_and(|(id, expected)| id == *summon && expected == *ally);
                if valid && let Some(field) = combat.battlefield.as_mut() {
                    field.summons.insert(summon.clone(), ally.clone());
                }
            }
        }
        GameEvent::CombatSummonExpired { summon } => {
            if let Some(combat) = state.combat.as_mut() {
                combat.expire_summon(summon);
            }
        }
        GameEvent::CombatSummonDismissed { summon } => {
            if let Some(GameEvent::CombatActionDeclared {
                action: CombatAction::DismissSummon { index },
            }) = events.first()
                && let Some(combat) = state.combat.as_mut()
                && combat
                    .available_summon_dismissals()
                    .iter()
                    .any(|(i, definition)| i == index && definition.id == *summon)
            {
                combat.dismiss_summon(*index);
            }
        }
        GameEvent::CombatSummonInteraction {
            summon,
            interactable,
        } => {
            if let Some(combat) = state.combat.as_mut() {
                let valid =
                    combat
                        .available_summon_interactions()
                        .iter()
                        .any(|(index, _, item)| {
                            combat
                                .setup
                                .battlefield
                                .as_ref()
                                .and_then(|map| map.tactics.as_ref())
                                .and_then(|tactics| tactics.summons.get(usize::from(*index)))
                                .is_some_and(|definition| {
                                    definition.id == *summon && item.id == *interactable
                                })
                        });
                if valid && let Some(field) = combat.battlefield.as_mut() {
                    field.disabled_interactables.insert(interactable.clone());
                }
            }
        }
        GameEvent::CombatObjectiveCompleted { objective } => {
            if let Some(combat) = state.combat.as_mut()
                && combat.satisfied_objectives().contains(objective)
                && let Some(field) = combat.battlefield.as_mut()
            {
                field.completed_objectives.insert(objective.clone());
            }
        }
        GameEvent::CombatThreatAdvanced { threat, step } => {
            if let Some(combat) = state.combat.as_mut()
                && combat
                    .next_threat_step()
                    .is_some_and(|(definition, next)| definition.id == *threat && next == *step)
                && let Some(field) = combat.battlefield.as_mut()
            {
                field.threat_progress = *step;
            }
        }
        GameEvent::CombatReactionOffered { pending } => {
            if let Some(combat) = state.combat.as_mut() {
                if let Some(attacker) = pending.attacker_opponent
                    && combat
                        .pending_additional_opponent_foresight
                        .as_ref()
                        .is_some_and(|prompt| prompt.attacker == attacker)
                {
                    combat.pending_additional_opponent_foresight = None;
                }
                combat.pending_enemy_attack = Some((**pending).clone());
                state.advance_combat_reaction_sequence();
            }
        }
        GameEvent::CombatAdditionalOpponentForesightOffered { pending } => {
            if let Some(combat) = state.combat.as_mut() {
                combat.pending_additional_opponent_foresight = Some((**pending).clone());
                state.advance_combat_reaction_sequence();
            }
        }
        GameEvent::CombatAdditionalOpponentConditionForesightOffered { pending } => {
            let scheduled = pending.movement_trigger.is_none();
            let movement = pending.movement_trigger.as_ref().is_some_and(|trigger| {
                let Some(combat) = state.combat.as_ref() else {
                    return false;
                };
                let condition_is_current = combat.conditions.iter().any(|active| {
                    active.target == CombatTarget::AdditionalOpponent(pending.attacker)
                        && active.condition == pending.condition
                        && active.rounds_remaining > 0
                        && active.save_dc.unwrap_or(pending.dc) == pending.dc
                });
                let opponent_exists = combat
                    .setup
                    .additional_opponents
                    .iter()
                    .any(|opponent| opponent.id == pending.attacker);
                let trigger_is_authored = ruleset_catalog
                    .conditions
                    .iter()
                    .find(|condition| condition.id == pending.condition)
                    .and_then(|condition| condition.movement_trigger.as_ref())
                    .is_some_and(|authored| {
                        authored.ability == trigger.ability
                            && authored.condition_on_failure == trigger.condition_on_failure
                            && authored.condition_rounds == trigger.condition_rounds
                            && authored.damage_on_failure == trigger.damage_on_failure
                    })
                    && trigger.ability == pending.ability;
                let opponent_moved = combat.movement_condition_opponent == Some(pending.attacker);
                condition_is_current && opponent_exists && trigger_is_authored && opponent_moved
            });
            if (scheduled || movement)
                && let Some(combat) = state.combat.as_mut()
            {
                combat.pending_additional_opponent_condition_foresight = Some((**pending).clone());
                state.advance_combat_reaction_sequence();
            }
        }
        GameEvent::CombatAdditionalOpponentMovementEffectsCompleted { opponent } => {
            if let Some(combat) = state.combat.as_mut() {
                if combat.movement_condition_opponent == Some(*opponent) {
                    combat.movement_condition_opponent = None;
                }
                if combat
                    .pending_additional_opponent_condition_foresight
                    .as_ref()
                    .is_some_and(|pending| {
                        pending.attacker == *opponent && pending.movement_trigger.is_some()
                    })
                {
                    combat.pending_additional_opponent_condition_foresight = None;
                }
            }
        }
        GameEvent::ForesightAdditionalOpponentConditionSaveChosen { .. } => {}
        GameEvent::CombatProtectionReactionOffered { pending } => {
            if let Some(combat) = state.combat.as_mut() {
                combat.pending_protection_attack = Some((**pending).clone());
                state.advance_combat_reaction_sequence();
            }
        }
        GameEvent::CombatProtectionReactionUsed { target } => {
            if let Some(combat) = state.combat.as_mut()
                && combat
                    .pending_protection_attack
                    .as_ref()
                    .is_some_and(|pending| pending.target == *target)
            {
                combat.pending_protection_attack = None;
                combat.player_reaction_used = true;
            }
        }
        GameEvent::CombatHostileSpellReactionOffered { pending } => {
            if let Some(combat) = state.combat.as_mut() {
                combat.pending_enemy_spell = Some(Box::new((**pending).clone()));
                state.advance_combat_reaction_sequence();
            }
        }
        GameEvent::CombatReactionDeclined => {
            if let Some(combat) = state.combat.as_mut() {
                combat.pending_enemy_attack = None;
                combat.pending_protection_attack = None;
                combat.pending_additional_opponent_foresight = None;
                combat.pending_enemy_spell = None;
                combat.pending_condition_resistance = None;
            }
        }
        GameEvent::CombatAttackResolved { attacker, hit, .. } => {
            let condition_target = match attacker {
                CombatActor::Player => CombatTarget::Player,
                CombatActor::Enemy => CombatTarget::Enemy,
            };
            let attack_target = event.combat_attack_target().unwrap_or(match attacker {
                CombatActor::Player => CombatTarget::Enemy,
                CombatActor::Enemy => CombatTarget::Player,
            });
            let declared = events[..event_index].iter().any(|event| {
                matches!(
                    event,
                    GameEvent::CombatActionDeclared { .. }
                        | GameEvent::CombatReactionChosen { .. }
                        | GameEvent::CombatReactionDeclined
                        | GameEvent::TargetedSpellCast(_)
                )
            });
            if declared && *hit {
                *pending_attack_condition_spend = Some(condition_target);
            } else if declared {
                spend_next_attack_conditions_at_target(
                    state,
                    ruleset_catalog,
                    condition_target,
                    attack_target,
                );
                *pending_attack_condition_spend = None;
            }
            if *attacker == CombatActor::Enemy
                && let Some(combat) = state.combat.as_mut()
            {
                combat.pending_enemy_attack = None;
            }
        }
        GameEvent::CombatOpponentAttackResolved { attacker, hit, .. } => {
            if !state.combat.as_ref().is_some_and(|combat| {
                combat
                    .additional_opponents
                    .iter()
                    .any(|opponent| opponent.id == *attacker && opponent.hit_points > 0)
            }) {
                return ReplayStep::Stop;
            }
            let condition_target = CombatTarget::AdditionalOpponent(*attacker);
            let declared = events[..event_index].iter().any(|event| {
                matches!(
                    event,
                    GameEvent::CombatActionDeclared { .. }
                        | GameEvent::CombatReactionChosen { .. }
                        | GameEvent::CombatReactionDeclined
                        | GameEvent::TargetedSpellCast(_)
                )
            });
            if declared && *hit {
                *pending_attack_condition_spend = Some(condition_target);
            } else if declared {
                spend_next_attack_conditions_at_target(
                    state,
                    ruleset_catalog,
                    condition_target,
                    CombatTarget::Player,
                );
                *pending_attack_condition_spend = None;
            }
            if let Some(combat) = state.combat.as_mut()
                && combat
                    .pending_enemy_attack
                    .as_ref()
                    .is_some_and(|pending| pending.attacker_opponent == Some(*attacker))
            {
                combat.pending_enemy_attack = None;
            }
            if let Some(combat) = state.combat.as_mut()
                && combat
                    .pending_additional_opponent_foresight
                    .as_ref()
                    .is_some_and(|pending| pending.attacker == *attacker)
            {
                combat.pending_additional_opponent_foresight = None;
            }
        }
        _ => unreachable!("event routed to the wrong replay handler"),
    }
    ReplayStep::Applied
}
