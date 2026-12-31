//! Ordered replay for combat actions, reactions, and rests.

use super::super::super::{
    CombatAction, CombatActor, GameCommand, GameEvent, GameState, active_dedications,
    attack_action_attack_count, condition_has_tag,
};
use super::super::{
    command_for_delayed_spell_check, replay_command_batch, replay_targeted_spell_cast,
};
use super::ReplayContext;

pub(super) enum Step {
    /// No event in this module owns the current batch entry.
    Unhandled,
    /// This module validated and applied a batch beginning at the current index.
    Applied(usize),
    /// The event matched this module, but its recorded batch was invalid.
    Invalid,
}

/// Routes combat and rest event families in their original replay order.
pub(super) fn replay(
    state: &mut GameState,
    events: &[GameEvent],
    index: usize,
    context: &ReplayContext<'_, '_>,
) -> Step {
    for handler in [
        replay_delayed_spell_events,
        replay_reaction_events,
        replay_short_rest_events,
        replay_long_rest_events,
        replay_combat_actions,
        replay_targeted_spell,
    ] {
        match handler(state, events, index, context) {
            Step::Unhandled => {}
            result => return result,
        }
    }
    Step::Unhandled
}

/// Replays delayed spell checks and their completion actions.
fn replay_delayed_spell_events(
    state: &mut GameState,
    events: &[GameEvent],
    index: usize,
    context: &ReplayContext<'_, '_>,
) -> Step {
    let runtime_rules = context.runtime_rules;
    if matches!(
        events.get(index),
        Some(GameEvent::CombatSpellCastingChecked { .. })
    ) {
        let cast = match events.get(index) {
            Some(GameEvent::CombatSpellCastingChecked {
                delayed: Some(pending),
                ..
            }) => &pending.cast,
            Some(GameEvent::CombatSpellCastingChecked { delayed: None, .. }) => {
                let Some(GameEvent::TargetedSpellCast(cast)) = events.get(index + 1) else {
                    return Step::Invalid;
                };
                cast
            }
            _ => return Step::Invalid,
        };
        let Some(command) = command_for_delayed_spell_check(cast) else {
            return Step::Invalid;
        };
        let Some(applied_count) =
            replay_command_batch(state, events, index, runtime_rules, &command)
        else {
            return Step::Invalid;
        };
        return Step::Applied(applied_count);
    }
    if matches!(
        events.get(index),
        Some(GameEvent::CombatActionDeclared {
            action: CombatAction::CompleteDelayedSpell
        })
    ) {
        let Some(applied_count) = replay_command_batch(
            state,
            events,
            index,
            runtime_rules,
            &GameCommand::CombatAction {
                action: CombatAction::CompleteDelayedSpell,
            },
        ) else {
            return Step::Invalid;
        };
        return Step::Applied(applied_count);
    }
    if matches!(
        events.get(index),
        Some(GameEvent::CombatActionDeclared {
            action: CombatAction::UseMetamorphMagic
        })
    ) {
        let change = events[index + 1..]
            .iter()
            .take(2)
            .find_map(|event| match event {
                GameEvent::CharacterMetamorphosed { change } => Some(change.clone()),
                _ => None,
            });
        let Some(change) = change else {
            return Step::Invalid;
        };
        let Some(applied_count) = replay_command_batch(
            state,
            events,
            index,
            runtime_rules,
            &GameCommand::UseMetamorphMagic { change },
        ) else {
            return Step::Invalid;
        };
        return Step::Applied(applied_count);
    }
    Step::Unhandled
}

/// Replays hostile condition resistance and combat reaction decisions.
fn replay_reaction_events(
    state: &mut GameState,
    events: &[GameEvent],
    index: usize,
    context: &ReplayContext<'_, '_>,
) -> Step {
    let runtime_rules = context.runtime_rules;
    if let Some(GameEvent::CombatConditionResisted { condition, .. }) = events.get(index) {
        let Some(applied_count) = replay_command_batch(
            state,
            events,
            index,
            runtime_rules,
            &GameCommand::ResistCombatCondition {
                condition: condition.clone(),
            },
        ) else {
            return Step::Invalid;
        };
        return Step::Applied(applied_count);
    }
    if let Some(event) = events.get(index) {
        let command = match event {
            GameEvent::CombatHazardConditionResisted { pending, .. } => {
                Some(GameCommand::ResistCombatCondition {
                    condition: pending.condition.clone(),
                })
            }
            GameEvent::CombatHazardConditionDeclined { .. } => {
                Some(GameCommand::DeclineCombatReaction)
            }
            _ => None,
        };
        if let Some(command) = command {
            let Some(applied_count) =
                replay_command_batch(state, events, index, runtime_rules, &command)
            else {
                return Step::Invalid;
            };
            return Step::Applied(applied_count);
        }
    }
    if matches!(events.get(index), Some(GameEvent::CombatReactionDeclined)) {
        let Some(applied_count) = replay_command_batch(
            state,
            events,
            index,
            runtime_rules,
            &GameCommand::DeclineCombatReaction,
        ) else {
            return Step::Invalid;
        };
        return Step::Applied(applied_count);
    }
    Step::Unhandled
}

/// Replays short-rest Hit Dice and spell-exchange batches.
fn replay_short_rest_events(
    state: &mut GameState,
    events: &[GameEvent],
    index: usize,
    context: &ReplayContext<'_, '_>,
) -> Step {
    let runtime_rules = context.runtime_rules;
    if let Some(GameEvent::ShortRestSpellExchange {
        exchange,
        hit_dice,
        slots,
    }) = events.get(index)
    {
        let Some(applied_count) = replay_command_batch(
            state,
            events,
            index,
            runtime_rules,
            &GameCommand::ShortRestWithSpellExchange {
                exchange: exchange.clone(),
                hit_dice: *hit_dice,
                slots: slots.clone(),
            },
        ) else {
            return Step::Invalid;
        };
        return Step::Applied(applied_count);
    }
    if let Some(GameEvent::ShortRestHitDieSpent { roll, .. }) = events.get(index) {
        let Some(die) = roll.request.dice.first() else {
            return Step::Invalid;
        };
        let Some(applied_count) = replay_command_batch(
            state,
            events,
            index,
            runtime_rules,
            &GameCommand::SpendShortRestHitDieOf { sides: die.sides },
        ) else {
            return Step::Invalid;
        };
        return Step::Applied(applied_count);
    }
    if let Some(GameEvent::ShortRestHitDice { rolls, slots, .. }) = events.get(index) {
        let Ok(count) = u8::try_from(rolls.len()) else {
            return Step::Invalid;
        };
        let Some(applied_count) = replay_command_batch(
            state,
            events,
            index,
            runtime_rules,
            &GameCommand::ShortRestWithHitDice {
                count,
                slots: slots.clone(),
            },
        ) else {
            return Step::Invalid;
        };
        return Step::Applied(applied_count);
    }
    if let Some(GameEvent::ShortRestSlotRecovery { slots, .. }) = events.get(index) {
        let Some(applied_count) = replay_command_batch(
            state,
            events,
            index,
            runtime_rules,
            &GameCommand::ShortRestWithSlotRecovery {
                slots: slots.clone(),
            },
        ) else {
            return Step::Invalid;
        };
        return Step::Applied(applied_count);
    }
    Step::Unhandled
}

/// Replays long-rest spell and mastery preparation batches.
fn replay_long_rest_events(
    state: &mut GameState,
    events: &[GameEvent],
    index: usize,
    context: &ReplayContext<'_, '_>,
) -> Step {
    let runtime_rules = context.runtime_rules;
    if let Some(GameEvent::LongRestMasteryExchange {
        spells,
        exchange,
        cantrip,
    }) = events.get(index)
    {
        let Some(applied_count) = replay_command_batch(
            state,
            events,
            index,
            runtime_rules,
            &GameCommand::RestWithMasteryExchange {
                spells: spells.clone(),
                exchange: exchange.clone(),
                cantrip: cantrip.clone(),
            },
        ) else {
            return Step::Invalid;
        };
        return Step::Applied(applied_count);
    }
    if let Some(GameEvent::LongRestCantripExchange { spells, exchange }) = events.get(index) {
        let Some(applied_count) = replay_command_batch(
            state,
            events,
            index,
            runtime_rules,
            &GameCommand::RestWithCantripExchange {
                spells: spells.clone(),
                exchange: exchange.clone(),
            },
        ) else {
            return Step::Invalid;
        };
        return Step::Applied(applied_count);
    }
    if let Some(GameEvent::LongRestPreparation { spells }) = events.get(index) {
        let Some(applied_count) = replay_command_batch(
            state,
            events,
            index,
            runtime_rules,
            &GameCommand::RestWithPreparation {
                spells: spells.clone(),
            },
        ) else {
            return Step::Invalid;
        };
        return Step::Applied(applied_count);
    }
    Step::Unhandled
}

/// Replays combat actions whose event batches need command validation.
fn replay_combat_actions(
    state: &mut GameState,
    events: &[GameEvent],
    index: usize,
    context: &ReplayContext<'_, '_>,
) -> Step {
    let runtime_rules = context.runtime_rules;
    let ruleset_catalog = context.ruleset_catalog;
    if let Some(GameEvent::CombatActionDeclared { action }) = events.get(index)
        && (matches!(
            action,
            CombatAction::UseSustainedSpell
                | CombatAction::Grapple
                | CombatAction::MartialGrapple
                | CombatAction::MartialPin
                | CombatAction::MartialTakedown
                | CombatAction::ReleaseGrapple
                | CombatAction::Disarm { .. }
                | CombatAction::MartialDisarm { .. }
                | CombatAction::MaintainDedication
                | CombatAction::ReleaseConcentration
                | CombatAction::DismissSummon { .. }
                | CombatAction::Intimidate
                | CombatAction::SenseHitPoints
                | CombatAction::RespondToSurrenderDemand { .. }
                | CombatAction::AttemptStabilization
                | CombatAction::RemoveActionRemovableCondition { .. }
                | CombatAction::DismissBonusCondition { .. }
                | CombatAction::UseCharmAction
                | CombatAction::CalmBeast
                | CombatAction::UseClassHealing { .. }
                | CombatAction::WeaponStrikeWithOffhand
                | CombatAction::CleaveExtraAttack
                | CombatAction::WeaponThrow
                | CombatAction::RecoverThrownWeapon { .. }
        ) || events[index..].iter().any(|candidate| {
            matches!(
                candidate,
                GameEvent::CombatConditionsEndedByDamage { .. }
                    | GameEvent::CombatConditionsEndedByCompanionDamage { .. }
                    | GameEvent::CombatHostileSpellCastingChecked { .. }
                    | GameEvent::CombatOffhandAttackStarted
                    | GameEvent::CombatOffhandAttackOffered
                    | GameEvent::CombatOffhandAttackDeclined
                    | GameEvent::CombatCleaveAttackStarted { .. }
                    | GameEvent::CombatCleaveAttackOffered { .. }
                    | GameEvent::CombatCleaveAttackDeclined
                    | GameEvent::CombatMartialGrappleOffered
                    | GameEvent::CombatPlayerSurrenderDemanded
                    | GameEvent::CombatOpponentDisabledTarget { .. }
            )
        }) || state.combat.as_ref().is_some_and(|combat| {
            combat.pending_martial_grapple
                || combat.pending_offhand_attack
                || combat.pending_cleave_attack.is_some()
                || combat.setup.movement.is_some()
                || combat.setup.enemy_basic_attack_damage_type.is_some()
                || combat.pending_hostile_delayed_spell.is_some()
                || (combat.dedication_upkeep_due
                    && !active_dedications(combat, ruleset_catalog).is_empty())
        }) || (matches!(
            action,
            CombatAction::WeaponStrike
                | CombatAction::WeaponStrikeRerollLowDamage
                | CombatAction::WeaponStrikeRerollSelectedLowDamage { .. }
                | CombatAction::WeaponStrikeVersatileTwoHanded
                | CombatAction::UnarmedStrike
        ) && attack_action_attack_count(state, ruleset_catalog) > 1)
            || state.combat.as_ref().is_some_and(|combat| {
                combat.conditions.iter().any(|active| {
                    active.rounds_remaining > 0
                        && condition_has_tag(
                            ruleset_catalog,
                            &active.condition,
                            crate::ConditionTag::DisadvantageOnNextAttack,
                        )
                })
            }))
    {
        let target = events[index..].iter().find_map(|event| match event {
            GameEvent::CombatAttackResolved {
                attacker: CombatActor::Player,
                target: Some(target),
                ..
            }
            | GameEvent::CombatBeastCalmed { target, .. } => Some(*target),
            _ => None,
        });
        let command = target.map_or(GameCommand::CombatAction { action: *action }, |target| {
            GameCommand::CombatActionAtTarget {
                action: *action,
                target,
            }
        });
        let Some(applied_count) =
            replay_command_batch(state, events, index, runtime_rules, &command)
        else {
            return Step::Invalid;
        };
        return Step::Applied(applied_count);
    }
    Step::Unhandled
}

/// Replays a targeted spell cast and its resolved event batch.
fn replay_targeted_spell(
    state: &mut GameState,
    events: &[GameEvent],
    index: usize,
    context: &ReplayContext<'_, '_>,
) -> Step {
    let runtime_rules = context.runtime_rules;
    if matches!(events.get(index), Some(GameEvent::TargetedSpellCast(_))) {
        let Some(applied_count) = replay_targeted_spell_cast(state, events, index, runtime_rules)
        else {
            return Step::Invalid;
        };
        return Step::Applied(applied_count);
    }
    Step::Unhandled
}
