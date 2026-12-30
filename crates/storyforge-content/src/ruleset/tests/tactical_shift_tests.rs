//! Validate the 2024 Fighter's Tactical Shift feature across copied profiles.

use std::path::Path;

use storyforge_core::{AtomicEffect, ContentId};

use super::super::{load_ruleset, validate_ruleset};

const FEATURE_ID: &str = "srd2024.feature.fighter.tactical-shift";
const CLASS_ID: &str = "srd2024.class.fighter";

#[test]
fn all_2024_profiles_grant_tactical_shift_with_fighter_level_five() {
    for root in [
        "../../rulesets/dnd-5e-2024-srd",
        "../../campaigns/srd-2024-wizard/ruleset",
        "../../campaigns/srd-2024-fighter/ruleset",
    ] {
        let ruleset = load_ruleset(&Path::new(env!("CARGO_MANIFEST_DIR")).join(root))
            .expect("the 2024 Fighter ruleset loads");
        assert!(validate_ruleset(&ruleset).is_empty(), "{root}");
        let feature = ruleset
            .catalog
            .features
            .iter()
            .find(|feature| feature.id.as_str() == FEATURE_ID)
            .expect("Tactical Shift exists in every 2024 profile");
        assert!(matches!(
            feature.effects.as_slice(),
            [AtomicEffect::TacticalShift { class, resource }]
                if class.as_str() == CLASS_ID && resource.as_str() == "srd2024.resource.second-wind"
        ));
        let progression = ruleset
            .catalog
            .magic_profiles
            .iter()
            .find(|profile| profile.class_id.as_str() == CLASS_ID)
            .expect("the Fighter progression is present");
        assert!(
            progression
                .class_progression
                .iter()
                .find(|row| row.class_level == 5)
                .is_some_and(|row| row
                    .feature_grants
                    .iter()
                    .any(|id| id.as_str() == FEATURE_ID))
        );
    }
}

#[test]
fn tactical_shift_rejects_a_missing_class_reference() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../rulesets/dnd-5e-2024-srd");
    let mut ruleset = load_ruleset(&root).expect("the 2024 SRD loads");
    let feature = ruleset
        .catalog
        .features
        .iter_mut()
        .find(|feature| feature.id.as_str() == FEATURE_ID)
        .expect("Tactical Shift exists");
    feature.effects = vec![AtomicEffect::TacticalShift {
        class: ContentId::new("test.class.missing").expect("valid test class ID"),
        resource: ContentId::new("srd2024.resource.second-wind").expect("valid resource ID"),
    }];

    assert!(
        validate_ruleset(&ruleset)
            .iter()
            .any(|diagnostic| diagnostic.code == "ruleset.missing-reference")
    );
}
