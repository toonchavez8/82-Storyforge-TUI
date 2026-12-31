//! Apply a resolved movement save and resume the opponent response.

use super::super::super::super::{
    ChaCha8Rng, CombatOutcome, CombatTarget, GameEvent, GameState, ResolvedMovementCondition,
    RulesetCatalog, append_combat_end, append_movement_condition_failure,
    append_movement_condition_saves_from_index, event_batch_downed_target, foresight_combat,
    project_conditions_from_events, rejected_command,
};
use super::super::super::{
    append_additional_opponent_responses, append_additional_opponent_turn_after_movement,
    finish_additional_opponent_turn,
};
use super::MovementSaveResolution;
use crate::PendingAdditionalOpponentConditionForesight;

pub(super) fn resume_after_movement_save(resolution: MovementSaveResolution<'_>) -> Vec<GameEvent> {
    let MovementSaveResolution {
        state,
        mut events,
        success,
        pending,
        trigger,
        condition_definition,
        ruleset,
        rng,
    } = resolution;
    let mut projected_state = state.clone();
    if matches!(
        events.get(1),
        Some(GameEvent::ForesightCombatRollUsed { .. })
    ) {
        foresight_combat::apply(&mut projected_state, &events, 1, ruleset);
    }
    let Some(mut projected_combat) = projected_state.combat.clone() else {
        return rejected_command("the pending movement save has no active duel".into());
    };
    projected_combat.pending_additional_opponent_condition_foresight = None;
    let target = CombatTarget::AdditionalOpponent(pending.attacker);
    projected_combat.conditions =
        project_conditions_from_events(&events, target, projected_combat.conditions);
    projected_state.combat = Some(projected_combat.clone());
    if !success {
        let Some(active) = projected_combat
            .conditions
            .iter()
            .find(|active| active.target == target && active.condition == pending.condition)
        else {
            return rejected_command(
                "the movement condition ended before its save resolved".into(),
            );
        };
        let triggered = ResolvedMovementCondition {
            active: active.clone(),
            title: condition_definition.title.clone(),
            trigger: trigger.clone(),
        };
        if let Err(error) = append_movement_condition_failure(
            &mut events,
            &projected_state,
            &mut projected_combat,
            target,
            ruleset,
            rng,
            &triggered,
        ) {
            return rejected_command(error);
        }
    }
    projected_combat.conditions =
        project_conditions_from_events(&events, target, projected_combat.conditions);
    projected_state.combat = Some(projected_combat.clone());
    if let Err(error) = append_remaining_movement_saves(
        &mut events,
        &mut projected_state,
        &mut projected_combat,
        pending,
        ruleset,
        rng,
    ) {
        return rejected_command(error);
    }
    if projected_combat.movement_condition_opponent == Some(pending.attacker) {
        return events;
    }
    continue_opponent_after_movement(
        events,
        projected_state,
        projected_combat,
        pending.attacker,
        ruleset,
        rng,
    )
}

fn append_remaining_movement_saves(
    events: &mut Vec<GameEvent>,
    state: &mut GameState,
    combat: &mut super::super::super::CombatState,
    pending: &PendingAdditionalOpponentConditionForesight,
    ruleset: &RulesetCatalog,
    rng: &mut ChaCha8Rng,
) -> Result<(), String> {
    let target = CombatTarget::AdditionalOpponent(pending.attacker);
    state.combat = Some(combat.clone());
    let movement_paused = append_movement_condition_saves_from_index(
        events,
        state,
        combat,
        target,
        ruleset,
        rng,
        pending.condition_index.saturating_add(1),
    )?;
    if movement_paused {
        return Ok(());
    }
    events.push(
        GameEvent::CombatAdditionalOpponentMovementEffectsCompleted {
            opponent: pending.attacker,
        },
    );
    combat.movement_condition_opponent = None;
    combat.conditions = project_conditions_from_events(events, target, combat.conditions.clone());
    state.combat = Some(combat.clone());
    Ok(())
}

fn continue_opponent_after_movement(
    mut events: Vec<GameEvent>,
    mut state: GameState,
    mut combat: super::super::super::CombatState,
    opponent: crate::OpponentId,
    ruleset: &RulesetCatalog,
    rng: &mut ChaCha8Rng,
) -> Vec<GameEvent> {
    let Some(definition) = combat
        .setup
        .additional_opponents
        .iter()
        .find(|definition| definition.id == opponent)
        .cloned()
    else {
        return rejected_command("the pending opponent left the encounter roster".into());
    };
    let Ok(paused) = append_additional_opponent_turn_after_movement(
        &mut events,
        &mut state,
        &mut combat,
        &definition,
        ruleset,
        rng,
    ) else {
        return rejected_command("the opponent's remaining turn could not be resolved".into());
    };
    if paused {
        return events;
    }
    let Ok(paused) = finish_additional_opponent_turn(
        &mut events,
        &mut state,
        &mut combat,
        opponent,
        ruleset,
        rng,
    ) else {
        return rejected_command("the opponent's end-of-turn effects could not be resolved".into());
    };
    if paused {
        return events;
    }
    if event_batch_downed_target(&events, CombatTarget::Player) {
        return append_combat_end(events, &combat, CombatOutcome::Defeat, &state);
    }
    append_additional_opponent_responses(events, &state, &combat, ruleset, rng, Some(opponent))
        .unwrap_or_else(rejected_command)
}
