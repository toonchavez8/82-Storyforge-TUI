//! Source-backed coverage for Web in both 2024 SRD catalogs.

use std::path::Path;

use storyforge_core::{
    CombatAreaKind, ConditionSaveTiming, MovementRestriction, RollMode, SpellEffect, SpellTargets,
};

use super::{load_ruleset, validate_ruleset};

#[test]
fn srd2024_web_models_restrained_area_saves_and_spellbook_eligibility() {
    for root in [
        "../../rulesets/dnd-5e-2024-srd",
        "../../campaigns/srd-2024-wizard/ruleset",
    ] {
        let ruleset = load_ruleset(&Path::new(env!("CARGO_MANIFEST_DIR")).join(root))
            .expect("the 2024 SRD ruleset loads");
        let diagnostics = validate_ruleset(&ruleset);
        assert!(diagnostics.is_empty(), "{diagnostics:#?}");

        let spell = ruleset
            .catalog
            .spells
            .iter()
            .find(|spell| spell.id.as_str() == "srd2024.spell.web")
            .expect("Web is present in both 2024 SRD spell catalogs");
        assert_eq!(spell.level, 2);
        assert_eq!(spell.school, "Conjuration");
        assert_eq!(
            spell.casting.targets,
            SpellTargets::PointWithin { feet: 60 }
        );
        assert!(spell.casting.concentration);
        assert!(matches!(
            spell.effects.as_slice(),
            [
                SpellEffect::Area {
                    radius_feet: 10,
                    effects,
                    ..
                },
                SpellEffect::CreateCombatArea {
                    kind: CombatAreaKind::DifficultTerrain,
                    radius_feet: 10,
                    duration_rounds: 10,
                    range_feet: 60,
                    ..
                }
            ] if matches!(effects.as_slice(), [SpellEffect::SavingThrow {
                ability,
                on_success,
                on_failure,
                half_damage_on_success: false,
                ..
            }] if ability.as_str() == "core.ability.dexterity"
                && on_success.is_empty()
                && matches!(on_failure.as_slice(), [SpellEffect::ApplyCondition {
                    condition,
                    rounds: 10,
                    ends_on_save: Some(save_ability),
                    save_timing: ConditionSaveTiming::StartOfTurn,
                    ..
                }] if condition.as_str() == "srd2024.condition.restrained"
                    && save_ability.as_str() == "core.ability.dexterity"))
        ));

        let restrained = ruleset
            .catalog
            .conditions
            .iter()
            .find(|condition| condition.id.as_str() == "srd2024.condition.restrained")
            .expect("Web's Restrained condition is defined");
        assert_eq!(restrained.attack_rolls_against, Some(RollMode::Advantage));
        assert_eq!(restrained.attack_rolls_by, Some(RollMode::Disadvantage));
        assert_eq!(
            restrained.disadvantage_on_saves,
            ["core.ability.dexterity".parse().expect("valid ability ID")]
        );
        assert_eq!(
            restrained.movement_restriction,
            Some(MovementRestriction::Stopped)
        );
        assert_eq!(
            restrained
                .action_escape_ability
                .as_ref()
                .map(storyforge_core::ContentId::as_str),
            Some("core.ability.strength")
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
            .find(|category| category.id.as_str() == "srd2024.category.mastery-2")
            .expect("the level-two Spell Mastery category exists");
        assert!(mastery.options.contains(&spell.id));
    }
}
