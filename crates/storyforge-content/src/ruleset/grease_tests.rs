//! Source-backed coverage for the 2024 Grease catalog entry.

use std::path::Path;

use storyforge_core::{CombatAreaKind, SpellEffect, SpellTargets};

use super::{load_ruleset, validate_ruleset};

#[test]
fn srd2024_grease_models_its_initial_save_and_persistent_terrain_in_both_packs() {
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
            .find(|spell| spell.id.as_str() == "srd2024.spell.grease")
            .expect("Grease is present in both 2024 SRD spell catalogs");
        assert_eq!(spell.level, 1);
        assert_eq!(spell.school, "Conjuration");
        assert_eq!(
            spell.casting.targets,
            SpellTargets::PointWithin { feet: 60 }
        );
        assert!(matches!(
            spell.effects.as_slice(),
            [
                SpellEffect::Area {
                    radius_feet: 5,
                    effects,
                    ..
                },
                SpellEffect::CreateCombatArea {
                    kind: CombatAreaKind::DifficultTerrain,
                    radius_feet: 5,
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
                    ..
                }] if condition.as_str() == "srd2024.condition.prone"))
        ));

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

        let spellbook = ruleset
            .catalog
            .creation_categories
            .iter()
            .find(|category| category.id.as_str() == "srd2024.category.spellbook")
            .expect("the initial spellbook category exists");
        assert!(
            spellbook
                .options
                .iter()
                .any(|option| option.as_str() == "srd2024.option.spell-grease")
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
