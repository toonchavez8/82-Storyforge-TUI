//! Source-backed coverage for the 2024 Longstrider catalog entry.

use std::path::Path;

use storyforge_core::{MovementRestriction, SpellEffect, SpellTargets};

use super::{load_ruleset, validate_ruleset};

#[test]
fn srd2024_longstrider_grants_the_source_speed_increase_in_both_packs() {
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
            .find(|spell| spell.id.as_str() == "srd2024.spell.longstrider")
            .expect("Longstrider is present in both 2024 SRD spell catalogs");
        assert_eq!(spell.level, 1);
        assert_eq!(spell.school, "Transmutation");
        assert_eq!(spell.casting.additional_targets_per_slot_above_base, 1);
        assert_eq!(spell.casting.maximum_targets_at_slot_level(1, 1), 1);
        assert_eq!(spell.casting.maximum_targets_at_slot_level(1, 2), 2);
        assert_eq!(spell.casting.maximum_targets_at_slot_level(1, 9), 9);
        assert_eq!(
            spell.casting.targets,
            SpellTargets::CreatureWithin { feet: 5 }
        );
        assert!(!spell.casting.concentration);
        assert!(matches!(
            spell.effects.as_slice(),
            [SpellEffect::ApplyCondition {
                condition,
                rounds: 600,
                ends_on_save: None,
                ..
            }] if condition.as_str() == "srd2024.condition.longstrider"
        ));

        let condition = ruleset
            .catalog
            .conditions
            .iter()
            .find(|condition| condition.id.as_str() == "srd2024.condition.longstrider")
            .expect("Longstrider's typed movement effect exists");
        assert_eq!(
            condition.movement_restriction,
            Some(MovementRestriction::IncreasedBy(10))
        );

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

        let mastery = ruleset
            .catalog
            .creation_categories
            .iter()
            .find(|category| category.id.as_str() == "srd2024.category.mastery-1")
            .expect("the level-one Spell Mastery category exists");
        assert!(mastery.options.contains(&spell.id));
    }
}

#[test]
fn cantrips_cannot_grant_additional_targets_by_slot_level() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../rulesets/dnd-5e-2024-srd");
    let mut ruleset = load_ruleset(&root).expect("the standalone 2024 SRD ruleset loads");
    let cantrip = ruleset
        .catalog
        .spells
        .iter_mut()
        .find(|spell| spell.level == 0)
        .expect("the ruleset includes a cantrip");
    cantrip.casting.additional_targets_per_slot_above_base = 1;
    let cantrip_id = cantrip.id.to_string();

    let diagnostics = validate_ruleset(&ruleset);

    assert!(diagnostics.iter().any(|diagnostic| {
        diagnostic.code == "ruleset.invalid-spell-target-upcast"
            && diagnostic.message.contains(&cantrip_id)
    }));
}
