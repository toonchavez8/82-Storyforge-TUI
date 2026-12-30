//! Source-backed Power Word Kill definitions in both 2024 SRD catalogs.

use std::path::Path;

use storyforge_core::{DiceGroup, SpellEffect, SpellTargets};

use super::{load_ruleset, validate_ruleset};

const PACKS: [&str; 2] = [
    "../../rulesets/dnd-5e-2024-srd",
    "../../campaigns/srd-2024-wizard/ruleset",
];

#[test]
fn power_word_kill_models_both_hit_point_branches_and_is_granted_to_wizards() {
    for pack in PACKS {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join(pack);
        let ruleset = load_ruleset(&root).expect("the 2024 SRD pack loads");
        assert!(validate_ruleset(&ruleset).is_empty());

        let catalog = &ruleset.catalog;
        let spell = catalog
            .spells
            .iter()
            .find(|spell| spell.id.as_str() == "srd2024.spell.power-word-kill")
            .expect("Power Word Kill exists in both catalogs");
        assert_eq!(spell.level, 9);
        assert_eq!(spell.school, "Enchantment");
        assert_eq!(
            spell.casting.targets,
            SpellTargets::VisibleCreatureWithin { feet: 60 }
        );
        assert!(matches!(
            spell.effects.as_slice(),
            [SpellEffect::ConditionalByTargetHitPoints {
                target_hit_points_at_most: 100,
                at_or_below,
                above,
            }] if matches!(at_or_below.as_ref(), SpellEffect::KillTarget)
                && matches!(above.as_ref(), SpellEffect::Damage {
                    dice,
                    damage_type,
                    double_damage_to_magic_resistance: false,
                } if dice == &[DiceGroup { count: 12, sides: 12 }]
                    && damage_type.as_str() == "srd2024.damage.psychic")
        ));
        let wizard = catalog
            .magic_profiles
            .iter()
            .find(|profile| profile.class_id.as_str() == "srd2024.class.wizard")
            .expect("the Wizard profile exists");
        assert!(wizard.spell_grants.iter().any(|grant| {
            grant.source.as_str() == "srd2024.class.wizard"
                && grant
                    .spells
                    .iter()
                    .any(|id| id.as_str() == "srd2024.spell.power-word-kill")
        }));
    }
}

#[test]
fn power_word_kill_rejects_a_zero_hit_point_threshold() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join(PACKS[0]);
    let mut ruleset = load_ruleset(&root).expect("the standalone 2024 SRD pack loads");
    let spell = ruleset
        .catalog
        .spells
        .iter_mut()
        .find(|spell| spell.id.as_str() == "srd2024.spell.power-word-kill")
        .expect("Power Word Kill exists in the catalog");
    let [
        SpellEffect::ConditionalByTargetHitPoints {
            target_hit_points_at_most,
            ..
        },
    ] = spell.effects.as_mut_slice()
    else {
        panic!("Power Word Kill has one conditional HP effect");
    };
    *target_hit_points_at_most = 0;

    assert!(validate_ruleset(&ruleset).iter().any(|diagnostic| {
        diagnostic.code == "ruleset.invalid-spell-effect"
            && diagnostic.message.contains("srd2024.spell.power-word-kill")
    }));
}
