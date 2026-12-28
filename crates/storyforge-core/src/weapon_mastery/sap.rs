//! Build the condition event for a selected Sap weapon.

use super::character_mastered_weapon;
use crate::{
    CharacterAggregate, CombatCondition, CombatTarget, ConditionTag, ContentId, EquipmentSlot,
    GameEvent, RulesetCatalog, WeaponMasteryProperty,
};

/// Builds Sap's replayable Disadvantage condition for the opponent.
pub(crate) fn sap_application_event(
    character: &CharacterAggregate,
    catalog: &RulesetCatalog,
    weapon_id: &ContentId,
    slot: EquipmentSlot,
    target: CombatTarget,
) -> Option<GameEvent> {
    let weapon = catalog.items.iter().find(|item| item.id == *weapon_id)?;
    if weapon
        .weapon_profile
        .as_ref()
        .is_none_or(|profile| profile.mastery != Some(WeaponMasteryProperty::Sap))
        || !character_mastered_weapon(character, catalog, weapon_id)
    {
        return None;
    }
    let definition = catalog.conditions.iter().find(|condition| {
        condition
            .tags
            .contains(&ConditionTag::DisadvantageOnNextAttack)
    })?;

    Some(GameEvent::CombatWeaponMasterySapApplied {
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
