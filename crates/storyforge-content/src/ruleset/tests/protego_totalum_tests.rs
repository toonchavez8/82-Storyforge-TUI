//! Source-backed validation for the W&W Protego Totalum and Omnifracto entries.

use std::path::Path;

use storyforge_core::{CombatAreaKind, SpellEffect, SpellTag, SpellTargets};

use super::super::{load_ruleset, validate_ruleset};

#[test]
fn protego_totalum_and_omnifracto_match_in_both_wands_and_wizards_catalogs() {
    for root in [
        "../../rulesets/wands-wizards",
        "../../campaigns/academy-demo/ruleset",
    ] {
        let ruleset = load_ruleset(&Path::new(env!("CARGO_MANIFEST_DIR")).join(root))
            .expect("the Wands & Wizards ruleset loads");
        assert!(validate_ruleset(&ruleset).is_empty(), "{root}");

        let barrier = ruleset
            .catalog
            .spells
            .iter()
            .find(|spell| spell.id.as_str() == "ww.spell.protego-totalum")
            .expect("Protego Totalum is present in both catalogs");
        assert_eq!(barrier.level, 6);
        assert!(barrier.casting.concentration);
        assert_eq!(barrier.casting.targets, SpellTargets::SelfOnly);
        assert!(barrier.tags.contains(&SpellTag::Defensive));
        assert!(matches!(
            barrier.effects.as_slice(),
            [SpellEffect::CreateCombatArea {
                kind: CombatAreaKind::SpellBarrier,
                radius_feet: 10,
                duration_rounds: 10,
                range_feet: 0,
                blocks_spell_levels_through: Some(5),
                blocks_spell_levels_per_slot_above_base: Some(1),
                ..
            }]
        ));

        let dispel = ruleset
            .catalog
            .spells
            .iter()
            .find(|spell| spell.id.as_str() == "ww.spell.omnifracto")
            .expect("Omnifracto is present in both catalogs");
        assert_eq!(
            dispel.casting.targets,
            SpellTargets::CreatureWithin { feet: 90 }
        );
        assert!(
            dispel
                .effects
                .iter()
                .any(|effect| matches!(effect, SpellEffect::DispelSpellsByConditionTag { .. }))
        );
        assert!(dispel.effects.iter().any(|effect| matches!(
            effect,
            SpellEffect::DispelCombatAreasBySpellTag {
                tag: SpellTag::Defensive
            }
        )));
    }
}
