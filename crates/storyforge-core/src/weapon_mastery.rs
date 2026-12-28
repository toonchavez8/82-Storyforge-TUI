//! Resolve selected Weapon Mastery choices back to weapon definitions.
//!
//! The character's existing category selections remain the source of truth.
//! Choice options carry one typed `weapon` ID in their ruleset values, which
//! lets combat ask whether the currently equipped item was selected without
//! adding another save field.

use crate::{
    CharacterAggregate, CharacterChoiceKind, CharacterOptionDefinition, CombatCondition,
    CombatTarget, ConditionTag, ContentId, EquipmentSlot, GameEvent, RuleValue, RulesetCatalog,
    WeaponMasteryProperty,
};

const WEAPON_VALUE_KEY: &str = "weapon";

/// Returns the weapon item referenced by a well-formed mastery option.
pub(crate) fn mastered_weapon_id(option: &CharacterOptionDefinition) -> Option<&ContentId> {
    match option.values.get(WEAPON_VALUE_KEY) {
        Some(RuleValue::Id(id)) => Some(id),
        _ => None,
    }
}

/// Checks whether a character selected the weapon kind in any mastery category.
#[must_use]
pub(crate) fn character_mastered_weapon(
    character: &CharacterAggregate,
    catalog: &RulesetCatalog,
    weapon_id: &ContentId,
) -> bool {
    for category in catalog
        .creation_categories
        .iter()
        .filter(|category| category.kind == CharacterChoiceKind::WeaponMastery)
    {
        let Some(selected) = character.selections.get(&category.id) else {
            continue;
        };
        for option_id in selected {
            let Some(option) = catalog
                .options
                .iter()
                .find(|option| option.id == *option_id && option.category == category.id)
            else {
                continue;
            };
            if mastered_weapon_id(option) == Some(weapon_id) {
                return true;
            }
        }
    }
    false
}

/// Builds a replayable Sap event when the selected weapon and ruleset support it.
///
/// Sap reuses the ruleset's next-attack condition tag, keeping duration and
/// condition state in the existing serialized combat model.
pub(crate) fn sap_application_event(
    character: &CharacterAggregate,
    catalog: &RulesetCatalog,
    weapon_id: &ContentId,
    slot: EquipmentSlot,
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
            target: CombatTarget::Enemy,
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

/// Builds a replayable Slow event when a selected weapon deals damage.
///
/// The movement restriction lives in the ruleset condition and uses the
/// existing combat duration model, so saves need no new fields.
pub(crate) fn slow_application_event(
    character: &CharacterAggregate,
    catalog: &RulesetCatalog,
    weapon_id: &ContentId,
    slot: EquipmentSlot,
    damage: i32,
    remaining_enemy_hp: i32,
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
            && condition.movement_restriction == Some(crate::MovementRestriction::ReducedBy(10))
    })?;

    Some(GameEvent::CombatWeaponMasterySlowApplied {
        slot,
        weapon: weapon_id.clone(),
        condition: CombatCondition {
            appearance_description: None,
            target: CombatTarget::Enemy,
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
