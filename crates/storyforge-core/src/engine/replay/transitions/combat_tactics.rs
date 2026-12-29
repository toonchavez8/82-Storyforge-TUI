//! Replays combat tactics events.

use super::super::super::{
    CombatAction, CombatActor, CombatState, CombatTarget, DiceGroup, GameEvent,
    counter_ability_modifier, inventory_with_duel_object, is_prone, martial_grapple_available,
    martial_takedown_available, owned_grapple, player_can_react, prone_condition_definition,
    prone_condition_snapshot, selected_nick_offhand_weapon, two_weapon_offhand_profile,
    validate_effect_roll, within_weapon_duel_range,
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
    let inventory_rules = context.inventory_rules;
    let ruleset_catalog = context.ruleset_catalog;
    match event {
        GameEvent::CombatOffhandAttackOffered => {
            let eligible = state.combat.as_ref().is_some_and(|combat| {
                !combat.pending_offhand_attack
                    && !combat.bonus_action_used
                    && combat.enemy_hp > 0
                    && selected_nick_offhand_weapon(state, ruleset_catalog).is_none()
                    && two_weapon_offhand_profile(state, ruleset_catalog)
                        .is_some_and(|profile| within_weapon_duel_range(combat, profile))
            });
            let valid = matches!(
                events.first(),
                Some(GameEvent::CombatActionDeclared {
                    action: CombatAction::WeaponStrike
                })
            ) && events[..event_index].iter().any(|prior| {
                matches!(
                    prior,
                    GameEvent::CombatAttackResolved {
                        attacker: CombatActor::Player,
                        ..
                    }
                )
            });
            if valid
                && eligible
                && let Some(combat) = state.combat.as_mut()
            {
                combat.pending_offhand_attack = true;
            }
        }
        GameEvent::CombatOffhandAttackDeclined => {
            let ended_turn = matches!(
                events.first(),
                Some(GameEvent::CombatActionDeclared {
                    action: CombatAction::EndTurn
                })
            );
            let cleave_defeated_primary = matches!(
                events.first(),
                Some(GameEvent::CombatActionDeclared {
                    action: CombatAction::CleaveExtraAttack
                })
            ) && events[..event_index].iter().any(|prior| {
                matches!(
                    prior,
                    GameEvent::CombatDamageApplied {
                        target: CombatTarget::Enemy,
                        remaining_hp: 0,
                        ..
                    }
                )
            });
            if (ended_turn || cleave_defeated_primary)
                && let Some(combat) = state.combat.as_mut()
                && combat.pending_offhand_attack
            {
                combat.pending_offhand_attack = false;
            }
        }
        GameEvent::CombatMartialGrappleOffered => {
            let valid = matches!(
                events.first(),
                Some(GameEvent::CombatActionDeclared {
                    action: CombatAction::UnarmedStrike
                })
            ) && events[..event_index].iter().any(|event| {
                matches!(
                    event,
                    GameEvent::CombatAttackResolved {
                        attacker: CombatActor::Player,
                        hit: true,
                        ..
                    }
                )
            }) && martial_grapple_available(state, ruleset_catalog);
            if valid && let Some(combat) = state.combat.as_mut() {
                combat.pending_martial_grapple = true;
            }
        }
        GameEvent::CombatMartialGrappleClosed { used } => {
            let valid_action = matches!(
                (used, events.first()),
                (
                    true,
                    Some(GameEvent::CombatActionDeclared {
                        action: CombatAction::MartialGrapple
                    })
                ) | (
                    false,
                    Some(GameEvent::CombatActionDeclared {
                        action: CombatAction::EndTurn
                    })
                )
            );
            if valid_action
                && let Some(combat) = state.combat.as_mut()
                && combat.pending_martial_grapple
            {
                combat.pending_martial_grapple = false;
                combat.bonus_action_used |= *used;
            }
        }
        GameEvent::CombatGrappleReleased { condition } => {
            let declared = matches!(
                events.first(),
                Some(GameEvent::CombatActionDeclared {
                    action: CombatAction::ReleaseGrapple
                })
            ) || (matches!(
                events.first(),
                Some(GameEvent::CombatActionDeclared {
                    action: CombatAction::MartialDisarm { take: true, .. }
                })
            ) && events[..event_index]
                .iter()
                .any(|event| matches!(event, GameEvent::CombatMartialDisarmTaken { .. })));
            if declared
                && let Some(combat) = state.combat.as_mut()
                && owned_grapple(combat, ruleset_catalog)
                    .is_some_and(|active| active.condition == *condition)
            {
                combat.conditions.retain(|active| {
                    active.target != CombatTarget::Enemy || active.condition != *condition
                });
            }
        }
        GameEvent::CombatMartialDisarmTaken { object } => {
            let declared = matches!(
                events.first(),
                Some(GameEvent::CombatActionDeclared {
                    action: CombatAction::MartialDisarm { take: true, .. }
                })
            );
            let won = events[..event_index].iter().any(|event| {
                matches!(event,
                    GameEvent::CombatDisarmResolved { object: selected, success: true, .. }
                        if selected == object
                )
            });
            let dropped = state.combat.as_ref().is_some_and(|combat| {
                combat.dropped_objects.last().is_some_and(|drop| {
                    drop.object == *object
                        && drop.distance_from_enemy_feet == 0
                        && drop.direction == crate::DuelObjectDirection::AtFeet
                }) && owned_grapple(combat, ruleset_catalog).is_some()
            });
            if declared
                && won
                && dropped
                && let Ok(inventory) = inventory_with_duel_object(state, object, inventory_rules)
                && let Some(combat) = state.combat.as_mut()
            {
                state.inventory = inventory;
                combat.dropped_objects.pop();
            }
        }
        GameEvent::CombatTakedownKnockedProne { condition } => {
            let declared = matches!(
                events.first(),
                Some(GameEvent::CombatActionDeclared {
                    action: CombatAction::MartialTakedown
                })
            );
            let successful_contest = events[..event_index].iter().any(|event| {
                matches!(
                    event,
                    GameEvent::CombatGrappleResolved { success: true, .. }
                )
            });
            let strike = events[..event_index].iter().any(|event| {
                matches!(
                    event,
                    GameEvent::CombatAttackResolved {
                        attacker: CombatActor::Player,
                        ..
                    }
                )
            });
            if declared
                && successful_contest
                && strike
                && martial_takedown_available(state, ruleset_catalog)
                && let Some(definition) = prone_condition_definition(ruleset_catalog)
                && definition.id == *condition
                && let Some(combat) = state.combat.as_mut()
                && !is_prone(&combat.conditions, ruleset_catalog, CombatTarget::Enemy)
            {
                combat.conditions = prone_condition_snapshot(&combat.conditions, definition);
            }
        }
        GameEvent::CombatCounterPrepared { counter } => {
            let valid = state.combat.as_ref().is_some_and(|combat| {
                combat.counters().iter().any(|definition| {
                    definition.id == *counter
                        && definition.known_by(state.character.as_ref())
                        && counter_ability_modifier(state, ruleset_catalog, definition).is_ok()
                })
            });
            if valid && let Some(combat) = state.combat.as_mut() {
                combat.prepared_counter = Some(counter.clone());
            }
        }
        GameEvent::CombatCounterResolved {
            counter,
            spell,
            roll,
            success,
        } => {
            let valid = state
                .combat
                .as_ref()
                .filter(|combat| player_can_react(combat, ruleset_catalog))
                .and_then(CombatState::pending_counter)
                .is_some_and(|definition| {
                    definition.id == *counter
                        && definition.known_by(state.character.as_ref())
                        && state
                            .combat
                            .as_ref()
                            .and_then(|combat| combat.pending_enemy_spell.as_ref())
                            .is_some_and(|pending| pending.action.spell == *spell)
                        && counter_ability_modifier(state, ruleset_catalog, definition).is_ok_and(
                            |modifier| {
                                validate_effect_roll(
                                    roll,
                                    &[DiceGroup {
                                        count: 1,
                                        sides: 20,
                                    }],
                                    modifier,
                                )
                                .is_ok()
                                    && *success == (roll.total >= i16::from(definition.difficulty))
                            },
                        )
                });
            if valid && let Some(combat) = state.combat.as_mut() {
                combat.prepared_counter = None;
                combat.player_reaction_used = true;
                if *success {
                    combat.pending_enemy_spell = None;
                    combat.pending_hostile_delayed_spell = None;
                }
            }
        }

        _ => unreachable!("event routed to the wrong replay handler"),
    }
    ReplayStep::Applied
}
