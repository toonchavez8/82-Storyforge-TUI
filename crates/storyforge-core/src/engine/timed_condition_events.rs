//! Deterministic early endings for secondary timed item conditions.
//!
//! Draught of Peace's indifference is represented separately from its one-hour
//! ward. Keeping trigger detection here lets combat resolution remain unaware
//! of potion-specific behavior while replay still checks the recorded cause.

use std::collections::BTreeSet;

use super::{CombatTarget, GameEvent, GameState, RulesetCatalog, SpellEffectApplication};
use crate::TimedConditionEndTrigger;

/// Appends one event for each active indifference overlay ended by this command.
pub(super) fn append_timed_condition_end_events(
    state: &GameState,
    ruleset: &RulesetCatalog,
    events: &mut Vec<GameEvent>,
) {
    let configured = ruleset
        .items
        .iter()
        .flat_map(|item| item.use_effects.values())
        .filter_map(|effect| effect.timed_condition.as_ref())
        .filter_map(|timed| timed.temporary_indifference_condition.as_ref())
        .cloned()
        .collect::<BTreeSet<_>>();
    if configured.is_empty() {
        return;
    }

    let active = state
        .combat
        .as_ref()
        .map(|combat| combat.conditions.as_slice())
        .or_else(|| {
            state
                .world
                .as_ref()
                .map(|world| world.timed_conditions.as_slice())
        })
        .unwrap_or_default()
        .iter()
        .filter(|condition| {
            condition.target == CombatTarget::Player
                && configured.contains(&condition.condition)
                && condition.rounds_remaining > 0
        })
        .map(|condition| condition.condition.clone());
    let applied_during_command = events.iter().filter_map(|event| match event {
        GameEvent::Item(item) => match item.as_ref() {
            crate::ItemEvent::ItemTimedConditionApplied(resolution) if !resolution.no_effect => {
                Some(resolution.additional_applied.iter())
            }
            _ => None,
        },
        _ => None,
    });
    let mut active = active.collect::<BTreeSet<_>>();
    for condition in applied_during_command.flatten() {
        if condition.target == CombatTarget::Player
            && condition.rounds_remaining > 0
            && configured.contains(&condition.condition)
        {
            active.insert(condition.condition.clone());
        }
    }
    let Some((trigger, cause)) =
        observed_trigger(events).map(|(trigger, cause)| (trigger, cause.clone()))
    else {
        return;
    };
    events.extend(
        active
            .into_iter()
            .map(|condition| GameEvent::TimedConditionEndedByTrigger {
                condition,
                trigger,
                cause: Box::new(cause.clone()),
            }),
    );
}

/// Checks the ordered command prefix for the source-defined break condition.
pub(crate) fn trigger_was_observed(
    events: &[GameEvent],
    expected: TimedConditionEndTrigger,
    cause: &GameEvent,
) -> bool {
    observed_trigger(events)
        .is_some_and(|(trigger, observed_cause)| trigger == expected && observed_cause == cause)
}

fn observed_trigger(events: &[GameEvent]) -> Option<(TimedConditionEndTrigger, &GameEvent)> {
    events.iter().find_map(|event| match event {
        GameEvent::CombatAttackResolved {
            attacker, target, ..
        } if *attacker == crate::CombatActor::Enemy
            && target.unwrap_or(CombatTarget::Player) == CombatTarget::Player =>
        {
            Some((TimedConditionEndTrigger::Attacked, event))
        }
        GameEvent::CombatOpponentAttackResolved { .. } => {
            Some((TimedConditionEndTrigger::Attacked, event))
        }
        GameEvent::TargetedSpellCast(cast)
            if cast
                .applications
                .iter()
                .any(|application| spell_harmed_target(application, CombatTarget::Player)) =>
        {
            Some((TimedConditionEndTrigger::SpellHarm, event))
        }
        GameEvent::TargetedSpellCast(cast) if cast.applications.iter().any(spell_harmed_ally) => {
            Some((TimedConditionEndTrigger::WitnessedAllyHarmed, event))
        }
        GameEvent::CombatHostileSpellCast(cast)
            if cast
                .applications
                .iter()
                .any(|application| spell_harmed_target(application, CombatTarget::Player)) =>
        {
            Some((TimedConditionEndTrigger::SpellHarm, event))
        }
        GameEvent::CombatHostileSpellCast(cast)
            if cast.applications.iter().any(spell_harmed_ally) =>
        {
            Some((TimedConditionEndTrigger::WitnessedAllyHarmed, event))
        }
        GameEvent::CombatHostileSpellDeflected(deflection)
            if deflection
                .applications
                .iter()
                .any(|application| spell_harmed_target(application, CombatTarget::Player)) =>
        {
            Some((TimedConditionEndTrigger::SpellHarm, event))
        }
        GameEvent::CombatHostileSpellDeflected(deflection)
            if deflection.applications.iter().any(spell_harmed_ally) =>
        {
            Some((TimedConditionEndTrigger::WitnessedAllyHarmed, event))
        }
        GameEvent::CombatDelayedSpellCompleted { applications }
            if applications
                .iter()
                .any(|application| spell_harmed_target(application, CombatTarget::Player)) =>
        {
            Some((TimedConditionEndTrigger::SpellHarm, event))
        }
        GameEvent::CombatDelayedSpellCompleted { applications }
            if applications.iter().any(spell_harmed_ally) =>
        {
            Some((TimedConditionEndTrigger::WitnessedAllyHarmed, event))
        }
        GameEvent::CombatDamageApplied {
            target: CombatTarget::Ally(_),
            amount,
            ..
        } if *amount > 0 => Some((TimedConditionEndTrigger::WitnessedAllyHarmed, event)),
        _ => None,
    })
}

fn spell_harmed_ally(application: &SpellEffectApplication) -> bool {
    match application {
        SpellEffectApplication::Damage {
            target: CombatTarget::Ally(_),
            previous_hit_points,
            current_hit_points,
            ..
        } => current_hit_points < previous_hit_points,
        SpellEffectApplication::RangedSpellAttack { on_hit, .. }
        | SpellEffectApplication::SavingThrow {
            effects: on_hit, ..
        }
        | SpellEffectApplication::SavingThrowAutomaticallySucceeded {
            effects: on_hit, ..
        } => on_hit.iter().any(spell_harmed_ally),
        SpellEffectApplication::Area { targets, .. } => targets.iter().any(|entry| {
            matches!(entry.target, CombatTarget::Ally(_))
                && entry.effects.iter().any(spell_harmed_ally)
        }),
        SpellEffectApplication::HitPointBudgetArea { targets, .. } => targets.iter().any(|entry| {
            matches!(entry.target, CombatTarget::Ally(_))
                && (entry.hit_points > 0
                    || entry
                        .condition_application
                        .as_deref()
                        .is_some_and(spell_harmed_ally))
        }),
        SpellEffectApplication::HostileSpellInterruption {
            condition_application: Some(nested),
            ..
        } => spell_harmed_ally(nested),
        _ => false,
    }
}

fn spell_harmed_target(application: &SpellEffectApplication, target: CombatTarget) -> bool {
    match application {
        SpellEffectApplication::Damage {
            target: damaged,
            previous_hit_points,
            current_hit_points,
            ..
        } => *damaged == target && current_hit_points < previous_hit_points,
        SpellEffectApplication::RangedSpellAttack { on_hit, .. }
        | SpellEffectApplication::SavingThrow {
            effects: on_hit, ..
        }
        | SpellEffectApplication::SavingThrowAutomaticallySucceeded {
            effects: on_hit, ..
        } => on_hit
            .iter()
            .any(|nested| spell_harmed_target(nested, target)),
        SpellEffectApplication::Area { targets, .. } => targets.iter().any(|entry| {
            entry.target == target
                && entry
                    .effects
                    .iter()
                    .any(|nested| spell_harmed_target(nested, target))
        }),
        SpellEffectApplication::HitPointBudgetArea { targets, .. } => targets.iter().any(|entry| {
            entry.target == target
                && (entry.hit_points > 0
                    || entry
                        .condition_application
                        .as_deref()
                        .is_some_and(|nested| spell_harmed_target(nested, target)))
        }),
        SpellEffectApplication::HostileSpellInterruption {
            condition_application: Some(nested),
            ..
        } => spell_harmed_target(nested, target),
        _ => false,
    }
}

/// Reports player-caused positive HP loss to a target across combat and spells.
///
/// A raw damage event needs a player attack or an explicitly player-used
/// damage action. This prevents environmental and opponent damage from being
/// mistaken for the player's harm when replay checks the relationship event.
pub(super) fn player_harmed_target(events: &[GameEvent], target: CombatTarget) -> bool {
    events.iter().any(|event| match event {
        GameEvent::CombatDamageApplied {
            target: damaged,
            amount,
            ..
        } => {
            *damaged == target
                && *amount > 0
                && events.iter().any(|event| match event {
                    GameEvent::CombatAttackResolved {
                        attacker: crate::CombatActor::Player,
                        target: Some(attacked),
                        hit: true,
                        ..
                    } => *attacked == target,
                    GameEvent::CombatActionDeclared {
                        action:
                            crate::CombatAction::UseSustainedSpell
                            | crate::CombatAction::UseInteractable { .. },
                    } => true,
                    _ => false,
                })
        }
        GameEvent::TargetedSpellCast(cast) => cast
            .applications
            .iter()
            .any(|application| spell_harmed_target(application, target)),
        GameEvent::CombatDelayedSpellCompleted { applications } => applications
            .iter()
            .any(|application| spell_harmed_target(application, target)),
        GameEvent::CombatHostileSpellDeflected(deflection) => deflection
            .applications
            .iter()
            .any(|application| spell_harmed_target(application, target)),
        _ => false,
    })
}
