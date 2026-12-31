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

pub(super) fn continue_after_condition_save(
    events: Vec<GameEvent>,
    mut state: GameState,
    mut combat: CombatState,
    pending: &PendingAdditionalOpponentConditionForesight,
    ruleset: &RulesetCatalog,
    rng: &mut ChaCha8Rng,
    next_condition_index: usize,
) -> Vec<GameEvent> {
    state.combat = Some(combat.clone());
    match pending.timing {
        crate::ConditionSaveTiming::StartOfTurn => continue_start_of_turn(
            events,
            &mut state,
            &mut combat,
            pending,
            ruleset,
            rng,
            next_condition_index,
        ),
        crate::ConditionSaveTiming::SpendAction => {
            continue_spend_action(events, &mut state, &mut combat, pending, ruleset, rng)
        }
        crate::ConditionSaveTiming::EndOfTurn => continue_end_of_turn(
            events,
            &mut state,
            &mut combat,
            pending,
            ruleset,
            rng,
            next_condition_index,
        ),
    }
}

fn continue_start_of_turn(
    events: Vec<GameEvent>,
    state: &mut GameState,
    combat: &mut CombatState,
    pending: &PendingAdditionalOpponentConditionForesight,
    ruleset: &RulesetCatalog,
    rng: &mut ChaCha8Rng,
    next_condition_index: usize,
) -> Vec<GameEvent> {
    let remaining = append_condition_saves_from_index(
        events,
        state,
        combat.conditions.clone(),
        ConditionSaveSchedule {
            target: CombatTarget::AdditionalOpponent(pending.attacker),
            timing: pending.timing,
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

fn continue_spend_action(
    mut events: Vec<GameEvent>,
    state: &mut GameState,
    combat: &mut CombatState,
    pending: &PendingAdditionalOpponentConditionForesight,
    ruleset: &RulesetCatalog,
    rng: &mut ChaCha8Rng,
) -> Vec<GameEvent> {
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

fn continue_end_of_turn(
    events: Vec<GameEvent>,
    state: &mut GameState,
    combat: &mut CombatState,
    pending: &PendingAdditionalOpponentConditionForesight,
    ruleset: &RulesetCatalog,
    rng: &mut ChaCha8Rng,
    next_condition_index: usize,
) -> Vec<GameEvent> {
    let remaining = append_condition_saves_from_index(
        events,
        state,
        combat.conditions.clone(),
        ConditionSaveSchedule {
            target: CombatTarget::AdditionalOpponent(pending.attacker),
            timing: pending.timing,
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
