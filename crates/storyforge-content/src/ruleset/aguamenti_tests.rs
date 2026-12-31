//! Source-backed validation for Aguamenti in both W&W catalogs.

use std::path::Path;

use storyforge_core::{CombatAreaKind, ConditionTag, SpellEffect, SpellTargets};

use super::{load_ruleset, validate_ruleset};

#[test]
fn aguamenti_maintains_a_forward_flame_dousing_cone_in_both_packs() {
    for root in [
        "../../rulesets/wands-wizards",
        "../../campaigns/academy-demo/ruleset",
    ] {
        let ruleset = load_ruleset(&Path::new(env!("CARGO_MANIFEST_DIR")).join(root))
            .expect("the W&W ruleset loads");
        assert!(validate_ruleset(&ruleset).is_empty());

        let spell = ruleset
            .catalog
            .spells
            .iter()
            .find(|spell| spell.id.as_str() == "ww.spell.aguamenti")
            .expect("Aguamenti is present in both W&W catalogs");
        assert_eq!(spell.level, 0);
        assert_eq!(spell.casting.targets, SpellTargets::SelfOnly);
        assert!(spell.casting.dedication);
        assert!(matches!(
            spell.effects.as_slice(),
            [SpellEffect::CreateCombatArea {
                kind: CombatAreaKind::FlameDousingCone,
                radius_feet: 30,
                duration_rounds: 10,
                range_feet: 0,
                allow_unattended_object_target: false,
                ..
            }]
        ));

        let flame = ruleset
            .catalog
            .conditions
            .iter()
            .find(|condition| condition.id.as_str() == "ww.condition.incendio-glacia")
            .expect("Incendio Glacia defines the W&W exposed flame");
        assert!(flame.tags.contains(&ConditionTag::ExposedFlame));
    }
}
