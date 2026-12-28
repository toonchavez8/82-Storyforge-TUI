//! Resolve selected Weapon Mastery choices and build their runtime events.
//!
//! Character selections remain the source of truth. Individual mastery
//! properties live in focused modules so combat and replay can share each
//! property's event contract without adding another save field.

mod push;
mod sap;
mod slow;
mod topple;
mod vex;

pub(crate) use push::{PUSH_DISTANCE_FEET, push_application_event};
pub(crate) use sap::sap_application_event;
pub(crate) use slow::slow_application_event;
pub(crate) use topple::topple_application_event;
pub(crate) use vex::vex_application_event;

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
