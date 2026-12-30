//! Source-backed Power Word Stun definitions in both 2024 SRD catalogs.

use std::path::Path;

use storyforge_core::{ConditionSaveTiming, ConditionTag, ContentId, SpellEffect, SpellTargets};

use super::{load_ruleset, validate_ruleset};

const PACKS: [&str; 2] = [
    "../../rulesets/dnd-5e-2024-srd",
    "../../campaigns/srd-2024-wizard/ruleset",
];

#[test]
fn power_word_stun_models_both_hit_point_branches_and_is_granted_to_wizards() {
    for pack in PACKS {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join(pack);
        let ruleset = load_ruleset(&root).expect("the 2024 SRD pack loads");
        assert!(validate_ruleset(&ruleset).is_empty());

        let catalog = &ruleset.catalog;
        let spell = catalog
            .spells
            .iter()
            .find(|spell| spell.id.as_str() == "srd2024.spell.power-word-stun")
            .expect("Power Word Stun exists in both catalogs");
        assert_eq!(spell.level, 8);
        assert_eq!(spell.school, "Enchantment");
        assert_eq!(
            spell.casting.targets,
            SpellTargets::VisibleCreatureWithin { feet: 60 }
        );
        assert!(matches!(
            spell.effects.as_slice(),
            [SpellEffect::ConditionalConditionByTargetHitPoints {
                target_hit_points_at_most: 150,
                at_or_below,
                above,
            }] if matches!(at_or_below.as_ref(), SpellEffect::ApplyCondition {
                condition,
                rounds: u16::MAX,
                ends_on_save: Some(ability),
                save_timing: ConditionSaveTiming::EndOfTurn,
                ..
            } if condition.as_str() == "srd2024.condition.stunned"
                && ability.as_str() == "core.ability.constitution")
                && matches!(above.as_ref(), SpellEffect::ApplyCondition {
                    condition,
                    rounds: 1,
                    ends_on_save: None,
                    ..
                } if condition.as_str() == "srd2024.condition.power-word-stun-speed-zero")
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
                    .any(|id| id.as_str() == "srd2024.spell.power-word-stun")
        }));

        let stunned = catalog
            .conditions
            .iter()
            .find(|condition| condition.id.as_str() == "srd2024.condition.stunned")
            .expect("the Stunned condition exists");
        assert!(stunned.prevents_actions);
        assert!(stunned.tags.contains(&ConditionTag::PreventsReactions));
        assert_eq!(
            stunned.attack_rolls_against,
            Some(storyforge_core::RollMode::Advantage)
        );
        assert_eq!(
            stunned.auto_fail_saves,
            [
                ContentId::new("core.ability.strength").expect("valid Strength ID"),
                ContentId::new("core.ability.dexterity").expect("valid Dexterity ID"),
            ]
        );
        assert_eq!(
            stunned.movement_restriction,
            Some(storyforge_core::MovementRestriction::Stopped)
        );

        let speed_zero = catalog
            .conditions
            .iter()
            .find(|condition| {
                condition.id.as_str() == "srd2024.condition.power-word-stun-speed-zero"
            })
            .expect("the above-threshold speed condition exists");
        assert_eq!(
            speed_zero.movement_restriction,
            Some(storyforge_core::MovementRestriction::Stopped)
        );
        assert!(!speed_zero.prevents_actions);
    }
}

#[test]
fn power_word_stun_rejects_zero_thresholds_and_non_condition_branches() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join(PACKS[0]);
    let mut ruleset = load_ruleset(&root).expect("the standalone 2024 SRD pack loads");
    {
        let spell = ruleset
            .catalog
            .spells
            .iter_mut()
            .find(|spell| spell.id.as_str() == "srd2024.spell.power-word-stun")
            .expect("Power Word Stun exists in the catalog");
        let [
            SpellEffect::ConditionalConditionByTargetHitPoints {
                target_hit_points_at_most,
                ..
            },
        ] = spell.effects.as_mut_slice()
        else {
            panic!("Power Word Stun has one conditional HP effect");
        };
        *target_hit_points_at_most = 0;
    }
    assert!(validate_ruleset(&ruleset).iter().any(|diagnostic| {
        diagnostic.code == "ruleset.invalid-spell-effect"
            && diagnostic.message.contains("srd2024.spell.power-word-stun")
    }));

    {
        let spell = ruleset
            .catalog
            .spells
            .iter_mut()
            .find(|spell| spell.id.as_str() == "srd2024.spell.power-word-stun")
            .expect("Power Word Stun exists in the catalog");
        let [
            SpellEffect::ConditionalConditionByTargetHitPoints {
                target_hit_points_at_most,
                above,
                ..
            },
        ] = spell.effects.as_mut_slice()
        else {
            panic!("Power Word Stun has one conditional HP effect");
        };
        *target_hit_points_at_most = 150;
        **above = SpellEffect::Stabilize;
    }
    assert!(validate_ruleset(&ruleset).iter().any(|diagnostic| {
        diagnostic.code == "ruleset.invalid-spell-effect"
            && diagnostic.message.contains("srd2024.spell.power-word-stun")
    }));
}
