//! Project the forced separation caused by a selected Push mastery.

use super::super::{CombatActor, CombatTarget, GameEvent, GameState, RulesetCatalog};

/// Adds a Push event and returns the state needed by the opponent's response.
pub(in crate::engine) fn append_push_mastery_after_hit(
    state: &GameState,
    catalog: &RulesetCatalog,
    weapon_id: &crate::ContentId,
    slot: crate::EquipmentSlot,
    target: CombatTarget,
    events: &mut Vec<GameEvent>,
) -> Option<GameState> {
    let event =
        crate::weapon_mastery::push_application_event(state, catalog, weapon_id, slot, target)?;
    let GameEvent::CombatWeaponMasteryPushApplied {
        target,
        pushed_feet,
        previous_distance_feet,
        current_distance_feet,
        ..
    } = &event
    else {
        unreachable!("Push builder returned a different event")
    };

    let mut projected = state.clone();
    let combat = projected.combat.as_mut()?;
    let target = target.unwrap_or(CombatTarget::Enemy);
    match target {
        CombatTarget::Enemy => {
            let opponent = combat.setup.opponent.as_mut()?;
            opponent.distance_feet = *current_distance_feet;
            if let Some(field) = combat.battlefield.as_mut() {
                field.duel_moved(
                    CombatActor::Enemy,
                    *previous_distance_feet,
                    *current_distance_feet,
                );
            }
        }
        CombatTarget::AdditionalOpponent(id) => {
            let pushed_position = combat.battlefield.as_mut().and_then(|field| {
                field.opponent_target_moved(
                    CombatTarget::AdditionalOpponent(id),
                    *previous_distance_feet,
                    *current_distance_feet,
                )
            });
            let opponent = combat
                .setup
                .additional_opponents
                .iter_mut()
                .find(|opponent| opponent.id == id)?;
            let side = opponent.position_feet.signum();
            opponent.position_feet = pushed_position.unwrap_or_else(|| {
                opponent
                    .position_feet
                    .saturating_add(side.saturating_mul(i32::from(*pushed_feet)))
            });
            opponent.targeting.distance_feet = *current_distance_feet;
        }
        // Player weapon mastery cannot move an encounter ally.
        CombatTarget::Player | CombatTarget::Ally(_) => return None,
    }
    events.push(event);
    Some(projected)
}
