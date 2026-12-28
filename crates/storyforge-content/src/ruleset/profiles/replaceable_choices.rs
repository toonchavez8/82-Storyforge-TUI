//! Validation for level-up choices that replace previously selected features.

use std::collections::BTreeSet;

use super::{
    ClassMagicProfile, ClassMagicProgression, CreationCategoryDefinition, Diagnostic,
    LevelUpChoiceGrant, RulesetCatalog, Severity,
};
use storyforge_core::AtomicEffect;

pub(super) fn validate_replaceable_choice_category(
    grant: &LevelUpChoiceGrant,
    category: &CreationCategoryDefinition,
    catalog: &RulesetCatalog,
    profile: &ClassMagicProfile,
    progression: &ClassMagicProgression,
    diagnostics: &mut Vec<Diagnostic>,
) {
    if !grant.replace_existing {
        return;
    }

    let mut granted_features = BTreeSet::new();
    let valid_options = category.options.iter().all(|option_id| {
        let Some(option) = catalog
            .options
            .iter()
            .find(|option| option.id == *option_id && option.category == grant.category)
        else {
            return false;
        };
        if !option.effects.is_empty() || !option.values.is_empty() || option.features.is_empty() {
            return false;
        }
        option.features.iter().all(|feature_id| {
            let Some(feature) = catalog
                .features
                .iter()
                .find(|feature| feature.id == *feature_id)
            else {
                return false;
            };
            granted_features.insert(feature_id)
                && feature
                    .effects
                    .iter()
                    .all(is_reversible_fighting_style_effect)
        })
    });
    if valid_options {
        return;
    }

    diagnostics.push(Diagnostic {
        severity: Severity::Error,
        code: "ruleset.invalid-replaceable-feature-choice",
        message: format!(
            "magic profile for `{}` has a replacement grant for `{}` at class level {} that cannot safely remove its previous option",
            profile.class_id, grant.category, progression.class_level
        ),
        path: None,
    });
}

fn is_reversible_fighting_style_effect(effect: &AtomicEffect) -> bool {
    matches!(
        effect,
        AtomicEffect::ArmorClassBonusWhileEquipped { .. }
            | AtomicEffect::WeaponDamageBonusWhileEquipped { .. }
            | AtomicEffect::WeaponDamageBonusWhileSoleWeaponEquipped { .. }
            | AtomicEffect::OffhandWeaponAbilityModifier
            | AtomicEffect::WeaponAttackBonusWhileEquipped { .. }
            | AtomicEffect::RerollLowWeaponDamageDiceWhileEquipped { .. }
            | AtomicEffect::MinimumWeaponDamageDieWhileEquipped { .. }
    )
}
