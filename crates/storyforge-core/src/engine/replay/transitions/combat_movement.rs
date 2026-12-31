//! Replays stable-identity movement on a multi-opponent battlefield.

use crate::{BattlefieldActor, CombatLifeState, CombatState, GameEvent, OpponentId};

use super::{ReplayContext, ReplayStep};

/// Applies one additional-opponent move when its identity and prior position match.
pub(super) fn apply(context: &mut ReplayContext<'_>, event: &GameEvent) -> ReplayStep {
    let GameEvent::CombatOpponentMoved {
        opponent,
        previous_position_feet,
        current_position_feet,
    } = event
    else {
        unreachable!("event routed to the wrong replay handler");
    };

    let Some(combat) = context.state.combat.as_mut() else {
        return ReplayStep::Applied;
    };
    let Some(movement_speed_feet) = combat
        .setup
        .additional_opponents
        .iter()
        .find(|definition| definition.id == *opponent)
        .map(|definition| definition.movement_speed_feet)
    else {
        return ReplayStep::Applied;
    };
    let is_conscious = combat
        .additional_opponents
        .iter()
        .find(|state| state.id == *opponent)
        .is_some_and(|state| state.effective_life_state() == CombatLifeState::Conscious);
    let actor = BattlefieldActor::AdditionalOpponent(*opponent);
    let Some(field) = combat.battlefield.as_ref() else {
        return ReplayStep::Applied;
    };
    let Some(saved_position) = field.positions.get(&actor) else {
        return ReplayStep::Applied;
    };
    let Some(player_position) = field.positions.get(&BattlefieldActor::Player).copied() else {
        return ReplayStep::Applied;
    };

    let movement_feet = previous_position_feet.abs_diff(*current_position_feet);
    let valid_position = (-65_535..=65_535).contains(current_position_feet);
    let new_distance = player_position.abs_diff(*current_position_feet);
    let Ok(new_distance_feet) = u16::try_from(new_distance) else {
        return ReplayStep::Applied;
    };
    if *saved_position != *previous_position_feet
        || !valid_position
        || movement_feet > u32::from(movement_speed_feet)
        || !is_conscious
    {
        return ReplayStep::Applied;
    }

    if let Some(field) = combat.battlefield.as_mut() {
        field.positions.insert(actor, *current_position_feet);
    }
    combat.movement_condition_opponent = Some(*opponent);
    update_target_distance(combat, *opponent, new_distance_feet);
    ReplayStep::Applied
}

/// Keeps authored target facts aligned with the saved battlefield after legacy movement.
pub(super) fn refresh_additional_opponent_distances(combat: &mut CombatState) {
    let Some(field) = combat.battlefield.as_ref() else {
        return;
    };
    let Some(player_position) = field.positions.get(&BattlefieldActor::Player).copied() else {
        return;
    };

    for definition in &mut combat.setup.additional_opponents {
        let Some(position) = field
            .positions
            .get(&BattlefieldActor::AdditionalOpponent(definition.id))
        else {
            continue;
        };
        if let Ok(distance_feet) = u16::try_from(player_position.abs_diff(*position)) {
            definition.targeting.distance_feet = distance_feet;
        }
    }
}

fn update_target_distance(combat: &mut CombatState, opponent: OpponentId, distance_feet: u16) {
    if let Some(definition) = combat
        .setup
        .additional_opponents
        .iter_mut()
        .find(|definition| definition.id == opponent)
    {
        definition.targeting.distance_feet = distance_feet;
    }
}
