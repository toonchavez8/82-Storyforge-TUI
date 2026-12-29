//! Build Push movement events for selected weapons and known eligible targets.

use super::character_mastered_weapon;
use crate::{
    CharacterAggregate, ContentId, CreatureSize, EquipmentSlot, GameEvent, GameState,
    RulesetCatalog, WeaponMasteryProperty,
};

/// Maximum separation a selected Push weapon can add after a hit.
pub(crate) const PUSH_DISTANCE_FEET: u16 = 10;

/// Builds the replayable movement event when a mastered Push weapon hits.
///
/// Legacy encounters may leave opponent size unknown. Those hits still deal
/// their weapon damage, while Push waits for authored size data to establish
/// that the target is Large or smaller.
pub(crate) fn push_application_event(
    state: &GameState,
    catalog: &RulesetCatalog,
    weapon_id: &ContentId,
    slot: EquipmentSlot,
    target: crate::CombatTarget,
) -> Option<GameEvent> {
    let character: &CharacterAggregate = state.character.as_ref()?;
    let combat = state.combat.as_ref()?;
    let (size, previous_distance_feet) = match target {
        crate::CombatTarget::Enemy => {
            let opponent = combat.setup.opponent?;
            (opponent.size?, opponent.distance_feet)
        }
        crate::CombatTarget::AdditionalOpponent(id) => {
            let opponent = combat
                .setup
                .additional_opponents
                .iter()
                .find(|opponent| opponent.id == id)?;
            (opponent.targeting.size?, opponent.targeting.distance_feet)
        }
        crate::CombatTarget::Player | crate::CombatTarget::Ally(_) => return None,
    };
    if size > CreatureSize::Large {
        return None;
    }

    let weapon = catalog.items.iter().find(|item| item.id == *weapon_id)?;
    if weapon
        .weapon_profile
        .as_ref()
        .is_none_or(|profile| profile.mastery != Some(WeaponMasteryProperty::Push))
        || !character_mastered_weapon(character, catalog, weapon_id)
    {
        return None;
    }

    let current_distance_feet = previous_distance_feet.saturating_add(PUSH_DISTANCE_FEET);
    let pushed_feet = current_distance_feet.saturating_sub(previous_distance_feet);
    (pushed_feet > 0).then(|| GameEvent::CombatWeaponMasteryPushApplied {
        slot,
        weapon: weapon_id.clone(),
        target: Some(target),
        previous_distance_feet,
        pushed_feet,
        current_distance_feet,
    })
}
