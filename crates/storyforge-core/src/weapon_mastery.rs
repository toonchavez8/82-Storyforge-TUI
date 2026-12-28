//! Resolve selected Weapon Mastery choices back to weapon definitions.
//!
//! The character's existing category selections remain the source of truth.
//! Choice options carry one typed `weapon` ID in their ruleset values, which
//! lets combat ask whether the currently equipped item was selected without
//! adding another save field.

use crate::{
    CharacterAggregate, CharacterChoiceKind, CharacterOptionDefinition, ContentId, RuleValue,
    RulesetCatalog,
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
