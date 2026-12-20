use serde::{Deserialize, Serialize};

use crate::{AtomicEffect, CharacterAggregate, RulesetCatalog};

/// A requested use of a character's transformation feature.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum MetamorphChange {
    /// Set a descriptive appearance, or restore the original with `None`.
    Appearance(Option<String>),
    /// Grow or remove aquatic adaptations.
    Aquatic(bool),
}

pub(crate) fn has_feature(character: &CharacterAggregate, catalog: &RulesetCatalog) -> bool {
    catalog.features.iter().any(|feature| {
        character.features.contains(&feature.id)
            && feature.effects.contains(&AtomicEffect::GrantMetamorphMagic)
    })
}

pub(crate) fn validate(
    character: &CharacterAggregate,
    catalog: &RulesetCatalog,
    change: &MetamorphChange,
) -> Result<(), String> {
    if !has_feature(character, catalog) {
        return Err("the character does not have Metamorph Magic".to_owned());
    }
    match change {
        MetamorphChange::Appearance(appearance) => {
            if appearance.as_ref().is_some_and(|value| {
                value.trim() != value
                    || value.is_empty()
                    || value.chars().count() > 160
                    || value.chars().any(char::is_control)
            }) {
                return Err("appearance must contain 1 to 160 visible characters".to_owned());
            }
            if character.transformed_appearance == *appearance {
                return Err("the appearance is already set".to_owned());
            }
        }
        MetamorphChange::Aquatic(enabled) if character.aquatic_adaptation == *enabled => {
            return Err("the aquatic adaptation is already set".to_owned());
        }
        MetamorphChange::Aquatic(_) => {}
    }
    Ok(())
}

pub(crate) fn apply(character: &mut CharacterAggregate, change: &MetamorphChange) {
    match change {
        MetamorphChange::Appearance(appearance) => {
            character.transformed_appearance.clone_from(appearance);
        }
        MetamorphChange::Aquatic(enabled) => character.aquatic_adaptation = *enabled,
    }
}
