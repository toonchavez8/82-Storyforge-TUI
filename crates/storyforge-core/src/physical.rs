use serde::{Deserialize, Serialize};

use crate::{
    AtomicEffect, CharacterAggregate, CharacterError, ContentId, CreatureSize, RulesetCatalog,
};

/// Rules for the standard fifth-edition carrying and lifting calculation.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CarryingRules {
    /// Ability score used to determine carrying capacity.
    pub strength_ability: ContentId,
    /// Pounds carried per point of the ability score for a Medium creature.
    pub pounds_per_strength: u16,
    /// Multiplier from carrying capacity to the push, drag, and lift limit.
    pub push_drag_lift_multiplier: u8,
}

/// Derived weight limits in half pounds, allowing exact Tiny-creature values.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CarryingLimits {
    /// Maximum carried weight, in half pounds.
    pub carry_half_pounds: u32,
    /// Maximum pushed, dragged, or lifted weight, in half pounds.
    pub push_drag_lift_half_pounds: u32,
}

impl CreatureSize {
    /// Width of the creature's occupied space on the duel's five-foot grid.
    pub(crate) const fn space_feet(self) -> u16 {
        match self {
            Self::Tiny | Self::Small | Self::Medium => 5,
            Self::Large => 10,
            Self::Huge => 15,
            Self::Gargantuan => 20,
        }
    }

    /// Returns the size a number of categories larger, capped at Gargantuan.
    #[must_use]
    pub const fn increased_by(self, categories: u8) -> Self {
        let index = self as u8;
        match index.saturating_add(categories) {
            0 => Self::Tiny,
            1 => Self::Small,
            2 => Self::Medium,
            3 => Self::Large,
            4 => Self::Huge,
            _ => Self::Gargantuan,
        }
    }

    const fn carrying_scale_in_halves(self) -> u32 {
        match self {
            Self::Tiny => 1,
            Self::Small | Self::Medium => 2,
            Self::Large => 4,
            Self::Huge => 8,
            Self::Gargantuan => 16,
        }
    }
}

pub(crate) fn can_move_through_larger(
    character: &CharacterAggregate,
    catalog: &RulesetCatalog,
) -> bool {
    catalog.features.iter().any(|feature| {
        character.features.contains(&feature.id)
            && feature
                .effects
                .contains(&AtomicEffect::MoveThroughLargerCreatures)
    })
}

pub(crate) fn creature_clearance(first: CreatureSize, second: CreatureSize) -> u16 {
    (first.space_feet() + second.space_feet()).div_ceil(10) * 5
}

pub(crate) fn character_size(
    character: &CharacterAggregate,
    catalog: &RulesetCatalog,
) -> Result<CreatureSize, CharacterError> {
    let mut size = None;
    for feature in catalog
        .features
        .iter()
        .filter(|feature| character.features.contains(&feature.id))
    {
        for effect in &feature.effects {
            if let AtomicEffect::SetCreatureSize(candidate) = effect {
                if size.is_some_and(|previous| previous != *candidate) {
                    return Err(CharacterError::ConflictingCreatureSizes);
                }
                size = Some(*candidate);
            }
        }
    }
    Ok(size.unwrap_or(CreatureSize::Medium))
}

pub(crate) fn carrying_limits(
    character: &CharacterAggregate,
    catalog: &RulesetCatalog,
    size: CreatureSize,
) -> Result<Option<CarryingLimits>, CharacterError> {
    let Some(rules) = &catalog.carrying else {
        return Ok(None);
    };
    let Some(score) = character.abilities.get(&rules.strength_ability) else {
        // An in-progress character may not have assigned ability scores yet.
        return Ok(None);
    };
    let mut increase = 0_u8;
    for feature in catalog
        .features
        .iter()
        .filter(|feature| character.features.contains(&feature.id))
    {
        for effect in &feature.effects {
            if let AtomicEffect::IncreaseCarryingSize(categories) = effect {
                increase = increase.saturating_add(*categories);
            }
        }
    }
    let effective_size = size.increased_by(increase);
    let carry = u32::try_from(*score)
        .map_err(|_| CharacterError::FormulaOverflow)?
        .checked_mul(u32::from(rules.pounds_per_strength))
        .and_then(|value| value.checked_mul(effective_size.carrying_scale_in_halves()))
        .ok_or(CharacterError::FormulaOverflow)?;
    let push_drag_lift = carry
        .checked_mul(u32::from(rules.push_drag_lift_multiplier))
        .ok_or(CharacterError::FormulaOverflow)?;
    Ok(Some(CarryingLimits {
        carry_half_pounds: carry,
        push_drag_lift_half_pounds: push_drag_lift,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::FeatureDefinition;

    fn fixture() -> (CharacterAggregate, RulesetCatalog) {
        let strength = ContentId::new("test.ability.strength").unwrap();
        let mut character =
            CharacterAggregate::new(ContentId::new("test.rules").unwrap(), "test".to_owned());
        character.abilities.insert(strength.clone(), 11);
        let catalog = RulesetCatalog {
            carrying: Some(CarryingRules {
                strength_ability: strength,
                pounds_per_strength: 15,
                push_drag_lift_multiplier: 2,
            }),
            ..RulesetCatalog::default()
        };
        (character, catalog)
    }

    fn feature(
        character: &mut CharacterAggregate,
        catalog: &mut RulesetCatalog,
        id: &str,
        effects: Vec<AtomicEffect>,
    ) {
        let id = ContentId::new(id).unwrap();
        character.features.insert(id.clone());
        catalog.features.push(FeatureDefinition {
            id,
            title: "Size feature".to_owned(),
            description: "Test size rules".to_owned(),
            prerequisites: Vec::new(),
            effects,
        });
    }

    #[test]
    fn carrying_uses_size_and_keeps_half_pounds() {
        for (size, increase, carry) in [
            (CreatureSize::Tiny, 0, 165),
            (CreatureSize::Small, 0, 330),
            (CreatureSize::Medium, 0, 330),
            (CreatureSize::Medium, 1, 660),
            (CreatureSize::Huge, 0, 1320),
            (CreatureSize::Gargantuan, 1, 2640),
        ] {
            let (mut character, mut catalog) = fixture();
            feature(
                &mut character,
                &mut catalog,
                "test.feature.size",
                vec![AtomicEffect::SetCreatureSize(size)],
            );
            if increase > 0 {
                feature(
                    &mut character,
                    &mut catalog,
                    "test.feature.carry",
                    vec![AtomicEffect::IncreaseCarryingSize(increase)],
                );
            }
            let actual = character_size(&character, &catalog).unwrap();
            assert_eq!(actual, size);
            let limits = carrying_limits(&character, &catalog, actual)
                .unwrap()
                .unwrap();
            assert_eq!(limits.carry_half_pounds, carry);
            assert_eq!(limits.push_drag_lift_half_pounds, carry * 2);
        }
    }

    #[test]
    fn conflicting_size_features_are_rejected() {
        let (mut character, mut catalog) = fixture();
        feature(
            &mut character,
            &mut catalog,
            "test.feature.small",
            vec![AtomicEffect::SetCreatureSize(CreatureSize::Small)],
        );
        feature(
            &mut character,
            &mut catalog,
            "test.feature.large",
            vec![AtomicEffect::SetCreatureSize(CreatureSize::Large)],
        );
        assert!(matches!(
            character_size(&character, &catalog),
            Err(CharacterError::ConflictingCreatureSizes)
        ));
        let large = ContentId::new("test.feature.large").unwrap();
        character.features.remove(&large);
        let before = character.clone();
        let option = crate::CharacterOptionDefinition {
            id: ContentId::new("test.option.large").unwrap(),
            category: ContentId::new("test.category.size").unwrap(),
            title: "Large".to_owned(),
            description: String::new(),
            details: Vec::new(),
            prerequisites: Vec::new(),
            effects: Vec::new(),
            features: vec![large],
            values: std::collections::BTreeMap::new(),
            metamagic: None,
        };
        assert!(matches!(
            crate::apply_option(&mut character, &option, &catalog),
            Err(CharacterError::ConflictingCreatureSizes)
        ));
        assert_eq!(character, before);
    }
}
