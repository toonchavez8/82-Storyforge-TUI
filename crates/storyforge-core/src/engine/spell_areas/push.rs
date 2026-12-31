//! Calculates and applies replay-validated area knockback snapshots.

use super::super::{AreaPushApplication, CombatTarget, GameState};
pub(in crate::engine) fn area_push_application(
    state: &GameState,
    target: CombatTarget,
    center: CombatTarget,
    center_feet_from_player: Option<u16>,
    pushed_feet: u16,
) -> Result<AreaPushApplication, String> {
    if matches!(
        target,
        CombatTarget::Enemy | CombatTarget::AdditionalOpponent(_)
    ) {
        let combat = state
            .combat
            .as_ref()
            .filter(|combat| combat.outcome.is_none())
            .ok_or_else(|| "area knockback requires an active duel".to_owned())?;
        let previous_position = combat
            .combatant_position_feet(target)
            .ok_or_else(|| "the pushed opponent has no encounter position".to_owned())?;
        let player_position = combat
            .combatant_position_feet(CombatTarget::Player)
            .ok_or_else(|| "the player has no encounter position".to_owned())?;
        let current_position = area_pushed_opponent_position(
            state,
            target,
            center,
            center_feet_from_player,
            pushed_feet,
        )?;
        let previous_distance_feet = u16::try_from(player_position.abs_diff(previous_position))
            .map_err(|_| "area knockback exceeds the supported duel distance".to_owned())?;
        let current_distance_feet = u16::try_from(player_position.abs_diff(current_position))
            .map_err(|_| "area knockback exceeds the supported duel distance".to_owned())?;
        return Ok(AreaPushApplication {
            pushed_feet,
            previous_distance_feet,
            current_distance_feet,
        });
    }

    let previous_distance_feet = state
        .combat
        .as_ref()
        .and_then(|combat| combat.setup.opponent.as_ref())
        .map(|opponent| opponent.distance_feet)
        .ok_or_else(|| {
            "area knockback requires an active duel with opponent distance".to_owned()
        })?;
    let current_distance_feet = previous_distance_feet
        .checked_add(pushed_feet)
        .ok_or_else(|| "area knockback exceeds the supported duel distance".to_owned())?;
    Ok(AreaPushApplication {
        pushed_feet,
        previous_distance_feet,
        current_distance_feet,
    })
}

pub(in crate::engine) fn apply_area_push(
    state: &mut GameState,
    target: CombatTarget,
    center: CombatTarget,
    center_feet_from_player: Option<u16>,
    snapshot: AreaPushApplication,
) -> Result<(), String> {
    if (center_feet_from_player.is_none() && target == center) || snapshot.pushed_feet == 0 {
        return Err(
            "area knockback must move a non-center target by a positive distance".to_owned(),
        );
    }
    let expected = area_push_application(
        state,
        target,
        center,
        center_feet_from_player,
        snapshot.pushed_feet,
    )?;
    if snapshot != expected {
        return Err("area knockback snapshot does not match the current duel state".to_owned());
    }
    if matches!(
        target,
        CombatTarget::Enemy | CombatTarget::AdditionalOpponent(_)
    ) {
        let current_position = area_pushed_opponent_position(
            state,
            target,
            center,
            center_feet_from_player,
            snapshot.pushed_feet,
        )?;
        let combat = state
            .combat
            .as_mut()
            .ok_or_else(|| "area knockback requires an active duel".to_owned())?;
        let battlefield_actor = match target {
            CombatTarget::Enemy => crate::BattlefieldActor::Opponent,
            CombatTarget::AdditionalOpponent(id) => crate::BattlefieldActor::AdditionalOpponent(id),
            CombatTarget::Player | CombatTarget::Ally(_) => {
                return Err("area knockback target is not an opponent".to_owned());
            }
        };
        if let Some(field) = combat.battlefield.as_mut() {
            field.positions.insert(battlefield_actor, current_position);
        }
        match target {
            CombatTarget::Enemy => {
                let opponent = combat
                    .setup
                    .opponent
                    .as_mut()
                    .ok_or_else(|| "the pushed opponent is no longer in the duel".to_owned())?;
                opponent.distance_feet = snapshot.current_distance_feet;
            }
            CombatTarget::AdditionalOpponent(id) => {
                let opponent = combat
                    .setup
                    .additional_opponents
                    .iter_mut()
                    .find(|opponent| opponent.id == id)
                    .ok_or_else(|| "the pushed opponent is no longer in the duel".to_owned())?;
                opponent.position_feet = current_position;
                opponent.targeting.distance_feet = snapshot.current_distance_feet;
            }
            CombatTarget::Player | CombatTarget::Ally(_) => {
                return Err("area knockback target is not an opponent".to_owned());
            }
        }
        return Ok(());
    }
    let opponent = state
        .combat
        .as_mut()
        .and_then(|combat| combat.setup.opponent.as_mut())
        .ok_or_else(|| {
            "area knockback requires an active duel with opponent distance".to_owned()
        })?;
    opponent.distance_feet = snapshot.current_distance_feet;
    Ok(())
}

/// Moves a visible opponent along the duel axis, away from the area center.
///
/// The model has one spatial axis, so a creature sharing the center's exact
/// coordinate has no represented direction in which to move.
fn area_pushed_opponent_position(
    state: &GameState,
    target: CombatTarget,
    center: CombatTarget,
    center_feet_from_player: Option<u16>,
    pushed_feet: u16,
) -> Result<i32, String> {
    let combat = state
        .combat
        .as_ref()
        .filter(|combat| combat.outcome.is_none())
        .ok_or_else(|| "area knockback requires an active duel".to_owned())?;
    let target_position = combat
        .combatant_position_feet(target)
        .ok_or_else(|| "the pushed opponent has no encounter position".to_owned())?;
    let center_position = center_feet_from_player
        .map(i32::from)
        .or_else(|| combat.combatant_position_feet(center))
        .ok_or_else(|| "the area center has no encounter position".to_owned())?;
    let direction = match target_position.cmp(&center_position) {
        std::cmp::Ordering::Less => -1,
        std::cmp::Ordering::Greater => 1,
        std::cmp::Ordering::Equal => {
            return Err(
                "an opponent sharing the area center's duel-axis position cannot be pushed"
                    .to_owned(),
            );
        }
    };
    let current_position = target_position
        .checked_add(direction * i32::from(pushed_feet))
        .ok_or_else(|| "area knockback exceeds the supported duel position".to_owned())?;
    if !(-65_535..=65_535).contains(&current_position) {
        return Err("area knockback exceeds the supported duel position".to_owned());
    }
    Ok(current_position)
}
