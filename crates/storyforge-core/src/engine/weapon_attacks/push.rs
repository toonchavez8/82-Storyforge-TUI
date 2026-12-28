//! Project the forced separation caused by a selected Push mastery.

use super::super::{CombatActor, GameEvent, GameState, RulesetCatalog};

/// Adds a Push event and returns the state needed by the opponent's response.
pub(in crate::engine) fn append_push_mastery_after_hit(
    state: &GameState,
    catalog: &RulesetCatalog,
    weapon_id: &crate::ContentId,
    slot: crate::EquipmentSlot,
    events: &mut Vec<GameEvent>,
) -> Option<GameState> {
    let event = crate::weapon_mastery::push_application_event(state, catalog, weapon_id, slot)?;
    let GameEvent::CombatWeaponMasteryPushApplied {
        previous_distance_feet,
        current_distance_feet,
        ..
    } = &event
    else {
        unreachable!("Push builder returned a different event")
    };

    let mut projected = state.clone();
    let combat = projected.combat.as_mut()?;
    let opponent = combat.setup.opponent.as_mut()?;
    opponent.distance_feet = *current_distance_feet;
    if let Some(field) = combat.battlefield.as_mut() {
        field.duel_moved(
            CombatActor::Enemy,
            *previous_distance_feet,
            *current_distance_feet,
        );
    }
    events.push(event);
    Some(projected)
}
