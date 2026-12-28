//! Build the movement condition event for a selected Slow weapon.

use super::character_mastered_weapon;
use crate::{
    CharacterAggregate, CombatCondition, CombatTarget, ContentId, EquipmentSlot, GameEvent,
    MovementRestriction, RulesetCatalog, WeaponMasteryProperty,
};

/// Builds Slow's replayable 10-foot Speed reduction after positive damage.
pub(crate) fn slow_application_event(
    character: &CharacterAggregate,
    catalog: &RulesetCatalog,
    weapon_id: &ContentId,
    slot: EquipmentSlot,
    damage: i32,
    remaining_enemy_hp: i32,
    target: CombatTarget,
) -> Option<GameEvent> {
    if damage <= 0 || remaining_enemy_hp <= 0 {
        return None;
    }
    let weapon = catalog.items.iter().find(|item| item.id == *weapon_id)?;
    if weapon
        .weapon_profile
        .as_ref()
        .is_none_or(|profile| profile.mastery != Some(WeaponMasteryProperty::Slow))
        || !character_mastered_weapon(character, catalog, weapon_id)
    {
        return None;
    }
    let definition = catalog.conditions.iter().find(|condition| {
        condition.title == "Slow"
            && condition.movement_restriction == Some(MovementRestriction::ReducedBy(10))
    })?;

    Some(GameEvent::CombatWeaponMasterySlowApplied {
        slot,
        weapon: weapon_id.clone(),
        condition: CombatCondition {
            appearance_description: None,
            target,
            condition: definition.id.clone(),
            source_spell: None,
            source_spell_level: None,
            concentration_slot_level: None,
            rounds_remaining: 1,
            ends_on_save: None,
            save_timing: crate::ConditionSaveTiming::EndOfTurn,
            save_dc: None,
            pending_damage: None,
            sustained_cast: None,
        },
    })
}
