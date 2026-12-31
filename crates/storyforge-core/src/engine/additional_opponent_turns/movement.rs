//! Position added opponents using their own speed and attack reach.

use super::super::{
    ChaCha8Rng, CombatState, CombatTarget, GameEvent, GameState, RulesetCatalog,
    append_movement_condition_saves_from_index, restricted_movement_speed,
};
use crate::{BattlefieldActor, OpponentId};

pub(super) fn move_opponent_toward_player(
    events: &mut Vec<GameEvent>,
    combat: &mut CombatState,
    id: OpponentId,
    ruleset: &RulesetCatalog,
    rng: &mut ChaCha8Rng,
    state: &GameState,
) -> Result<(), String> {
    let Some(definition) = combat
        .setup
        .additional_opponents
        .iter()
        .find(|definition| definition.id == id)
    else {
        return Err("the moving opponent is not in the encounter roster".to_owned());
    };
    let actor = BattlefieldActor::AdditionalOpponent(id);
    let player_position = combat
        .battlefield
        .as_ref()
        .and_then(|field| field.positions.get(&BattlefieldActor::Player).copied())
        .unwrap_or(0);
    let previous = combat
        .battlefield
        .as_ref()
        .and_then(|field| field.positions.get(&actor).copied())
        .unwrap_or(definition.position_feet);
    let distance = previous.abs_diff(player_position);
    let stopping_distance = u32::from(definition.attack_range_feet);
    if distance <= stopping_distance {
        return Ok(());
    }
    let base_speed = restricted_movement_speed(
        &combat.conditions,
        ruleset,
        CombatTarget::AdditionalOpponent(id),
        definition.movement_speed_feet,
    );
    let movement = (distance - stopping_distance).min(u32::from(base_speed));
    if movement == 0 {
        return Ok(());
    }
    let direction = if previous > player_position { -1 } else { 1 };
    let current = previous.saturating_add(direction * i32::try_from(movement).unwrap_or(i32::MAX));
    let distance_feet = u16::try_from(current.abs_diff(player_position))
        .map_err(|_| "the opponent's moved distance exceeds the supported range".to_owned())?;
    events.push(GameEvent::CombatOpponentMoved {
        opponent: id,
        previous_position_feet: previous,
        current_position_feet: current,
    });
    if let Some(definition) = combat
        .setup
        .additional_opponents
        .iter_mut()
        .find(|definition| definition.id == id)
    {
        definition.position_feet = current;
        definition.targeting.distance_feet = distance_feet;
    }
    if let Some(field) = combat.battlefield.as_mut() {
        field.positions.insert(actor, current);
    }
    let paused = append_movement_condition_saves_from_index(
        events,
        state,
        combat,
        CombatTarget::AdditionalOpponent(id),
        ruleset,
        rng,
        0,
    )?;
    if !paused {
        events.push(GameEvent::CombatAdditionalOpponentMovementEffectsCompleted { opponent: id });
    }
    Ok(())
}

pub(super) fn opponent_can_attack_player(combat: &CombatState, id: OpponentId) -> bool {
    let Some(definition) = combat
        .setup
        .additional_opponents
        .iter()
        .find(|definition| definition.id == id)
    else {
        return false;
    };
    let actor = BattlefieldActor::AdditionalOpponent(id);
    let player_position = combat
        .battlefield
        .as_ref()
        .and_then(|field| field.positions.get(&BattlefieldActor::Player).copied())
        .unwrap_or(0);
    let opponent_position = combat
        .battlefield
        .as_ref()
        .and_then(|field| field.positions.get(&actor).copied())
        .unwrap_or(definition.position_feet);
    opponent_position.abs_diff(player_position) <= u32::from(definition.attack_range_feet)
        && combat.cover_between_actors(&actor, &BattlefieldActor::Player) != crate::Cover::Full
}
