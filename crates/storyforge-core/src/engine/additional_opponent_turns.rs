//! Resolve added opponents in the authored order after the legacy opponent.
//!
//! Each response uses the stable encounter ID for movement, conditions, attack
//! replay, and reaction continuation. The primary opponent remains on its
//! existing tactical and spell-capable path in `enemy_turns`.

use super::{
    ChaCha8Rng, CombatOutcome, CombatState, CombatTarget, GameEvent, GameState, RulesetCatalog,
    append_combat_end, append_condition_action_save, append_condition_turn_end,
    append_condition_turn_start, append_round_advance, condition_prevents_actions,
    event_batch_downed_target, foresight_combat, foresight_spell, project_conditions_from_events,
};
use crate::{DuelOpponentDefinition, OpponentId};

mod attack;
mod movement;
mod pending_attack;
mod pending_condition_foresight;
mod pending_foresight;

use attack::append_opponent_attack;
use movement::{move_opponent_toward_player, opponent_can_attack_player};
pub(super) use pending_attack::append_pending_additional_opponent_attack_resolution;
pub(super) use pending_condition_foresight::resolve_pending_additional_opponent_condition_foresight;
pub(super) use pending_foresight::resolve_pending_additional_opponent_attack_foresight;

pub(super) fn has_living_additional_opponents(events: &[GameEvent], combat: &CombatState) -> bool {
    let mut projected = combat.clone();
    project_opponent_hit_points(events, &mut projected);
    projected
        .additional_opponents
        .iter()
        .any(|opponent| opponent.hit_points > 0)
}

/// Resolves each added opponent after `after`, then advances the round once.
///
/// A paused attack returns without ending its turn; reaction resolution calls
/// this again with that attacker's ID so the roster resumes at the next entry.
pub(super) fn append_additional_opponent_responses(
    mut events: Vec<GameEvent>,
    state: &GameState,
    combat: &CombatState,
    ruleset: &RulesetCatalog,
    rng: &mut ChaCha8Rng,
    after: Option<OpponentId>,
) -> Result<Vec<GameEvent>, String> {
    let definitions = combat.setup.additional_opponents.clone();
    let start_index = match after {
        Some(id) => definitions
            .iter()
            .position(|definition| definition.id == id)
            .map(|index| index + 1)
            .ok_or_else(|| "the pending attacker is not in the encounter roster".to_owned())?,
        None => 0,
    };
    let mut projected_combat = combat.clone();
    project_opponent_hit_points(&events, &mut projected_combat);
    let mut projected_state = state.clone();
    projected_state.combat = Some(projected_combat.clone());
    for (index, event) in events.iter().enumerate() {
        match event {
            GameEvent::ForesightCombatRollUsed { .. } => {
                foresight_combat::apply(&mut projected_state, &events, index, ruleset);
            }
            GameEvent::ForesightSpellRollUsed { .. } => {
                foresight_spell::apply(&mut projected_state, &events, index, ruleset);
            }
            _ => {}
        }
    }
    if let Some(projected) = projected_state.combat.as_ref() {
        projected_combat = projected.clone();
    }

    for definition in definitions.iter().skip(start_index) {
        let target = CombatTarget::AdditionalOpponent(definition.id);
        if opponent_hit_points(&projected_combat, definition.id) <= 0 {
            continue;
        }

        let (next_events, mut turn_combat) = append_condition_turn_start(
            events,
            &projected_state,
            &projected_combat,
            target,
            ruleset,
            rng,
        )?;
        events = next_events;
        if has_pending_condition_foresight(&events) {
            return Ok(events);
        }
        turn_combat.conditions =
            project_conditions_from_events(&events, target, turn_combat.conditions);
        project_opponent_hit_points(&events, &mut turn_combat);
        projected_state.combat = Some(turn_combat.clone());

        if append_additional_opponent_turn(
            &mut events,
            &mut projected_state,
            &mut turn_combat,
            definition,
            ruleset,
            rng,
        )? {
            return Ok(events);
        }

        if finish_additional_opponent_turn(
            &mut events,
            &mut projected_state,
            &mut turn_combat,
            definition.id,
            ruleset,
            rng,
        )? {
            return Ok(events);
        }
        projected_combat = turn_combat;
        projected_state.combat = Some(projected_combat.clone());
    }

    Ok(append_round_advance(
        events,
        &projected_combat,
        &projected_state,
    ))
}

pub(super) fn append_additional_opponent_turn(
    events: &mut Vec<GameEvent>,
    state: &mut GameState,
    combat: &mut CombatState,
    definition: &DuelOpponentDefinition,
    ruleset: &RulesetCatalog,
    rng: &mut ChaCha8Rng,
) -> Result<bool, String> {
    let id = definition.id;
    if opponent_hit_points(combat, id) <= 0 {
        return Ok(false);
    }
    move_opponent_toward_player(events, combat, id, ruleset, rng, state)?;
    if has_pending_condition_foresight(events) {
        return Ok(true);
    }
    append_additional_opponent_turn_after_movement(events, state, combat, definition, ruleset, rng)
}

/// Resolves the action and end effects after movement has already completed.
///
/// A movement-triggered Foresight prompt resumes here so the opponent is not
/// moved a second time after the player answers it.
pub(super) fn append_additional_opponent_turn_after_movement(
    events: &mut Vec<GameEvent>,
    state: &mut GameState,
    combat: &mut CombatState,
    definition: &DuelOpponentDefinition,
    ruleset: &RulesetCatalog,
    rng: &mut ChaCha8Rng,
) -> Result<bool, String> {
    let id = definition.id;
    combat.conditions = project_conditions_from_events(
        events,
        CombatTarget::AdditionalOpponent(id),
        combat.conditions.clone(),
    );
    project_opponent_hit_points(events, combat);
    state.combat = Some(combat.clone());
    if opponent_hit_points(combat, id) <= 0 {
        return Ok(false);
    }
    let target = CombatTarget::AdditionalOpponent(id);
    if condition_prevents_actions(combat, target, ruleset) {
        let (next_events, _action_spent) = append_condition_action_save(
            std::mem::take(events),
            state,
            combat,
            target,
            ruleset,
            rng,
        )?;
        *events = next_events;
        return Ok(has_pending_condition_foresight(events));
    }
    if opponent_can_attack_player(combat, id)
        && append_opponent_attack(events, state, combat, definition, ruleset, rng)?
    {
        return Ok(true);
    }
    Ok(false)
}

pub(super) fn finish_additional_opponent_turn(
    events: &mut Vec<GameEvent>,
    state: &mut GameState,
    combat: &mut CombatState,
    id: OpponentId,
    ruleset: &RulesetCatalog,
    rng: &mut ChaCha8Rng,
) -> Result<bool, String> {
    if event_batch_downed_target(events, CombatTarget::Player) {
        *events = append_combat_end(std::mem::take(events), combat, CombatOutcome::Defeat, state);
        return Ok(true);
    }
    let (next_events, ended) = append_condition_turn_end(
        std::mem::take(events),
        state,
        combat,
        CombatTarget::AdditionalOpponent(id),
        ruleset,
        rng,
    )?;
    *events = next_events;
    if has_pending_condition_foresight(events) || ended {
        return Ok(true);
    }
    combat.conditions = project_conditions_from_events(
        events,
        CombatTarget::AdditionalOpponent(id),
        combat.conditions.clone(),
    );
    project_opponent_hit_points(events, combat);
    state.combat = Some(combat.clone());
    if event_batch_downed_target(events, CombatTarget::Player) {
        *events = append_combat_end(std::mem::take(events), combat, CombatOutcome::Defeat, state);
        return Ok(true);
    }
    Ok(false)
}

fn has_pending_condition_foresight(events: &[GameEvent]) -> bool {
    matches!(
        events.last(),
        Some(GameEvent::CombatAdditionalOpponentConditionForesightOffered { .. })
    )
}

fn project_opponent_hit_points(events: &[GameEvent], combat: &mut CombatState) {
    for event in events {
        if let GameEvent::CombatDamageApplied {
            target: CombatTarget::AdditionalOpponent(id),
            remaining_hp,
            ..
        } = event
            && let Some(opponent) = combat
                .additional_opponents
                .iter_mut()
                .find(|opponent| opponent.id == *id)
        {
            opponent.hit_points = *remaining_hp;
        }
    }
}

fn opponent_hit_points(combat: &CombatState, id: OpponentId) -> i32 {
    combat
        .additional_opponents
        .iter()
        .find(|opponent| opponent.id == id)
        .map_or(0, |opponent| opponent.hit_points)
}

fn player_hit_points(events: &[GameEvent], state: &GameState) -> i32 {
    let mut hit_points = state
        .player_character
        .as_ref()
        .map_or(0, |player| player.hp);
    for event in events {
        match event {
            GameEvent::CombatDamageApplied {
                target: CombatTarget::Player,
                remaining_hp,
                ..
            }
            | GameEvent::CombatPlayerHealed { hp: remaining_hp } => hit_points = *remaining_hp,
            _ => {}
        }
    }
    hit_points
}
