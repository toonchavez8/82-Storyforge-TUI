//! Validate object-centered Darkness in both checked-in 2024 Wizard catalogs.

use std::path::Path;

use storyforge_core::{CombatAreaKind, SpellEffect, SpellTargets};

use super::super::{load_ruleset, validate_ruleset};

#[test]
fn darkness_allows_uncovered_unattended_object_targets_in_both_profiles() {
    for root in [
        "../../rulesets/dnd-5e-2024-srd",
        "../../campaigns/srd-2024-wizard/ruleset",
    ] {
        let ruleset = load_ruleset(&Path::new(env!("CARGO_MANIFEST_DIR")).join(root))
            .expect("the 2024 SRD ruleset loads");
        assert!(validate_ruleset(&ruleset).is_empty(), "{root}");
        let darkness = ruleset
            .catalog
            .spells
            .iter()
            .find(|spell| spell.id.as_str() == "srd2024.spell.darkness")
            .expect("Darkness exists in both rulesets");
        assert_eq!(
            darkness.casting.targets,
            SpellTargets::PointWithin { feet: 60 }
        );
        assert!(darkness.casting.concentration);
        assert!(matches!(
            darkness.effects.as_slice(),
            [SpellEffect::CreateCombatArea {
                kind: CombatAreaKind::HeavyObscurement,
                radius_feet: 15,
                duration_rounds: 100,
                range_feet: 60,
                allow_unattended_object_target: true,
                ..
            }]
        ));
    }
}
