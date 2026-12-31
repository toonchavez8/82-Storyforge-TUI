//! Resume an opponent response at the phase after its selected condition save.

use super::super::super::{
    ChaCha8Rng, CombatOutcome, CombatState, CombatTarget, ConditionSaveSchedule, GameEvent,
    GameState, RulesetCatalog, append_combat_end, append_condition_end_damage,
    append_condition_saves_from_index, event_batch_downed_target, project_conditions_from_events,
    rejected_command,
};
use super::super::{
    append_additional_opponent_responses, append_additional_opponent_turn,
    finish_additional_opponent_turn,
};
use crate::PendingAdditionalOpponentConditionForesight;

/// Snapshot needed to continue an added opponent after a paused save resolves.
///
/// Keeping the replay projection and save schedule together prevents the three
/// continuation paths from accidentally resuming with different state.
pub(super) struct ConditionSaveContinuation<'a> {
    pub(super) events: Vec<GameEvent>,
    pub(super) state: &'a mut GameState,
    pub(super) combat: &'a mut CombatState,
    pub(super) pending: &'a PendingAdditionalOpponentConditionForesight,
    pub(super) timing: crate::ConditionSaveTiming,
    pub(super) ruleset: &'a RulesetCatalog,
    pub(super) rng: &'a mut ChaCha8Rng,
    pub(super) next_condition_index: usize,
}

pub(super) fn continue_after_condition_save(
    continuation: ConditionSaveContinuation<'_>,
) -> Vec<GameEvent> {
    continuation.state.combat = Some(continuation.combat.clone());
    match continuation.timing {
        crate::ConditionSaveTiming::StartOfTurn => continue_start_of_turn(continuation),
        crate::ConditionSaveTiming::SpendAction => continue_spend_action(continuation),
        crate::ConditionSaveTiming::EndOfTurn => continue_end_of_turn(continuation),
    }
}

fn continue_start_of_turn(continuation: ConditionSaveContinuation<'_>) -> Vec<GameEvent> {
    let ConditionSaveContinuation {
        events,
        state,
        combat,
        pending,
        timing,
        ruleset,
        rng,
        next_condition_index,
    } = continuation;
    let remaining = append_condition_saves_from_index(
        events,
        state,
        combat.conditions.clone(),
        ConditionSaveSchedule {
            target: CombatTarget::AdditionalOpponent(pending.attacker),
            timing,
            max_saves: None,
        },
        ruleset,
        rng,
        next_condition_index,
    );
    let Ok(mut events) = remaining else {
        return rejected_command("the remaining condition saves could not be resolved".into());
    };
    if is_condition_choice_pending(&events) {
        return events;
    }
    combat.conditions = project_conditions_from_events(
        &events,
        CombatTarget::AdditionalOpponent(pending.attacker),
        combat.conditions.clone(),
    );
    state.combat = Some(combat.clone());
    let Some(definition) = combat
        .setup
        .additional_opponents
        .iter()
        .find(|definition| definition.id == pending.attacker)
        .cloned()
    else {
        return rejected_command("the pending opponent left the encounter roster".into());
    };
    let Ok(paused) =
        append_additional_opponent_turn(&mut events, state, combat, &definition, ruleset, rng)
    else {
        return rejected_command("the opponent's remaining turn could not be resolved".into());
    };
    if paused {
        return events;
    }
    let Ok(paused) =
        finish_additional_opponent_turn(&mut events, state, combat, pending.attacker, ruleset, rng)
    else {
        return rejected_command("the opponent's end-of-turn effects could not be resolved".into());
    };
    if paused {
        return events;
    }
    append_responses_after_saved_condition(events, state, combat, pending, ruleset, rng)
}

fn continue_spend_action(continuation: ConditionSaveContinuation<'_>) -> Vec<GameEvent> {
    let ConditionSaveContinuation {
        mut events,
        state,
        combat,
        pending,
        ruleset,
        rng,
        ..
    } = continuation;
    let Ok(paused) =
        finish_additional_opponent_turn(&mut events, state, combat, pending.attacker, ruleset, rng)
    else {
        return rejected_command("the opponent's end-of-turn effects could not be resolved".into());
    };
    if paused {
        return events;
    }
    append_responses_after_saved_condition(events, state, combat, pending, ruleset, rng)
}

fn continue_end_of_turn(continuation: ConditionSaveContinuation<'_>) -> Vec<GameEvent> {
    let ConditionSaveContinuation {
        events,
        state,
        combat,
        pending,
        timing,
        ruleset,
        rng,
        next_condition_index,
    } = continuation;
    let remaining = append_condition_saves_from_index(
        events,
        state,
        combat.conditions.clone(),
        ConditionSaveSchedule {
            target: CombatTarget::AdditionalOpponent(pending.attacker),
            timing,
            max_saves: None,
        },
        ruleset,
        rng,
        next_condition_index,
    );
    let Ok(events) = remaining else {
        return rejected_command("the remaining condition saves could not be resolved".into());
    };
    if is_condition_choice_pending(&events) {
        return events;
    }
    let Ok((events, ended)) = append_condition_end_damage(
        events,
        state,
        combat,
        CombatTarget::AdditionalOpponent(pending.attacker),
        ruleset,
        rng,
    ) else {
        return rejected_command("condition end effects could not be resolved".into());
    };
    if ended {
        return events;
    }
    combat.conditions = project_conditions_from_events(
        &events,
        CombatTarget::AdditionalOpponent(pending.attacker),
        combat.conditions.clone(),
    );
    if event_batch_downed_target(&events, CombatTarget::Player) {
        return append_combat_end(events, combat, CombatOutcome::Defeat, state);
    }
    append_responses_after_saved_condition(events, state, combat, pending, ruleset, rng)
}

fn append_responses_after_saved_condition(
    events: Vec<GameEvent>,
    state: &GameState,
    combat: &CombatState,
    pending: &PendingAdditionalOpponentConditionForesight,
    ruleset: &RulesetCatalog,
    rng: &mut ChaCha8Rng,
) -> Vec<GameEvent> {
    append_additional_opponent_responses(
        events,
        state,
        combat,
        ruleset,
        rng,
        Some(pending.attacker),
    )
    .unwrap_or_else(rejected_command)
}

fn is_condition_choice_pending(events: &[GameEvent]) -> bool {
    matches!(
        events.last(),
        Some(GameEvent::CombatAdditionalOpponentConditionForesightOffered { .. })
    )
}
