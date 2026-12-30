//! Source-backed coverage for the 2024 Greater Invisibility catalog entry.

use std::path::Path;

use storyforge_core::{RollMode, SpellEffect, SpellTargets};

use super::{load_ruleset, validate_ruleset};

#[test]
fn srd2024_greater_invisibility_grants_its_duel_attack_modes_in_both_packs() {
    for root in [
        "../../rulesets/dnd-5e-2024-srd",
        "../../campaigns/srd-2024-wizard/ruleset",
    ] {
        let ruleset = load_ruleset(&Path::new(env!("CARGO_MANIFEST_DIR")).join(root))
            .expect("the 2024 SRD ruleset loads");
        assert!(validate_ruleset(&ruleset).is_empty());

        let spell = ruleset
            .catalog
            .spells
            .iter()
            .find(|spell| spell.id.as_str() == "srd2024.spell.greater-invisibility")
            .expect("Greater Invisibility is present in both 2024 SRD spell catalogs");
        assert_eq!(spell.level, 4);
        assert_eq!(spell.school, "Illusion");
        assert_eq!(spell.casting.targets, SpellTargets::SelfOnly);
        assert!(spell.casting.concentration);
        assert!(matches!(
            spell.effects.as_slice(),
            [SpellEffect::ApplyCondition {
                condition,
                rounds: 10,
                ..
            }] if condition.as_str() == "srd2024.condition.greater-invisibility"
        ));

        let condition = ruleset
            .catalog
            .conditions
            .iter()
            .find(|condition| condition.id.as_str() == "srd2024.condition.greater-invisibility")
            .expect("the Invisible combat condition is present");
        assert_eq!(condition.attack_rolls_by, Some(RollMode::Advantage));
        assert_eq!(condition.attack_rolls_against, Some(RollMode::Disadvantage));

        let wizard = ruleset
            .catalog
            .magic_profiles
            .iter()
            .find(|profile| profile.class_id.as_str() == "srd2024.class.wizard")
            .expect("the Wizard spellcasting profile exists");
        assert!(
            wizard
                .spell_grants
                .iter()
                .any(|grant| grant.spells.contains(&spell.id))
        );
    }
}
