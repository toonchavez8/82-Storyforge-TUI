//! Replay-check the saved choice window for a Cleave extra attack.

use crate::{CombatAction, GameEvent, PendingCleaveAttack};

use super::super::super::weapon_mastery_cleave::{
    cleave_targets_for_weapon, cleave_trigger_in_events,
};
use super::{ReplayContext, ReplayStep};

pub(super) fn apply(
    context: &mut ReplayContext<'_>,
    event_index: usize,
    event: &GameEvent,
) -> ReplayStep {
    let state = &mut *context.state;
    let events = context.events;
    let catalog = context.ruleset_catalog;
    match event {
        GameEvent::CombatCleaveAttackOffered {
            source_target,
            weapon,
            slot,
        } => {
            let trigger = cleave_trigger_in_events(state, catalog, events, event_index);
            let eligible = state.combat.as_ref().is_some_and(|combat| {
                combat.outcome.is_none()
                    && combat.pending_cleave_attack.is_none()
                    && combat.cleave_used_round != Some(combat.round)
                    && trigger == Some((*source_target, weapon.clone(), *slot))
                    && !cleave_targets_for_weapon(
                        state,
                        combat,
                        *source_target,
                        weapon,
                        *slot,
                        catalog,
                    )
                    .is_empty()
            });
            if eligible && let Some(combat) = state.combat.as_mut() {
                combat.pending_cleave_attack = Some(PendingCleaveAttack {
                    source_target: *source_target,
                    weapon: weapon.clone(),
                    slot: *slot,
                });
            }
        }
        GameEvent::CombatCleaveAttackStarted {
            source_target,
            target,
            weapon,
            slot,
        } => {
            let eligible = matches!(
                events.first(),
                Some(GameEvent::CombatActionDeclared {
                    action: CombatAction::CleaveExtraAttack
                })
            ) && state.combat.as_ref().is_some_and(|combat| {
                combat.cleave_used_round != Some(combat.round)
                    && combat
                        .pending_cleave_attack
                        .as_ref()
                        .is_some_and(|pending| {
                            pending.source_target == *source_target
                                && pending.weapon == *weapon
                                && pending.slot == *slot
                        })
                    && cleave_targets_for_weapon(
                        state,
                        combat,
                        *source_target,
                        weapon,
                        *slot,
                        catalog,
                    )
                    .contains(target)
            });
            if eligible && let Some(combat) = state.combat.as_mut() {
                combat.pending_cleave_attack = None;
                combat.cleave_used_round = Some(combat.round);
            }
        }
        GameEvent::CombatCleaveAttackDeclined => {
            if matches!(
                events.first(),
                Some(GameEvent::CombatActionDeclared {
                    action: CombatAction::EndTurn
                })
            ) && let Some(combat) = state.combat.as_mut()
                && combat.pending_cleave_attack.is_some()
            {
                combat.pending_cleave_attack = None;
            }
        }
        _ => {}
    }
    ReplayStep::Applied
}
