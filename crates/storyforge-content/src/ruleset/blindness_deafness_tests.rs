//! Source-backed catalog coverage for the 2024 Blindness/Deafness spell.

use std::path::Path;

use storyforge_core::{ConditionSaveTiming, ConditionTag, RollMode, SpellEffect, SpellTargets};

use super::{load_ruleset, validate_ruleset};

#[test]
fn srd2024_blindness_deafness_models_the_repeat_save_and_spell_mastery_choice() {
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
            .find(|spell| spell.id.as_str() == "srd2024.spell.blindness-deafness")
            .expect("Blindness/Deafness is in both 2024 SRD spell catalogs");
        assert_eq!(spell.level, 2);
        assert_eq!(spell.school, "Transmutation");
        assert_eq!(
            spell.casting.targets,
            SpellTargets::VisibleCreatureWithin { feet: 120 }
        );
        assert_eq!(spell.casting.additional_targets_per_slot_above_base, 1);
        assert!(!spell.casting.concentration);
        assert!(matches!(
            spell.effects.as_slice(),
            [SpellEffect::SavingThrow {
                ability,
                on_success,
                on_failure,
                half_damage_on_success: false,
                upcast,
            }] if ability.as_str() == "core.ability.constitution"
                && on_success.is_empty()
                && upcast.is_empty()
                && matches!(
                    on_failure.as_slice(),
                    [SpellEffect::ApplyCondition {
                        condition,
                        rounds: 10,
                        ends_on_save: Some(save),
                        save_timing: ConditionSaveTiming::EndOfTurn,
                        ..
                    }] if condition.as_str() == "srd2024.condition.blindness-deafness"
                        && save.as_str() == "core.ability.constitution"
                )
        ));

        let condition = ruleset
            .catalog
            .conditions
            .iter()
            .find(|condition| condition.id.as_str() == "srd2024.condition.blindness-deafness")
            .expect("the spell's Blinded condition is present");
        assert!(condition.tags.contains(&ConditionTag::Blinded));
        assert_eq!(condition.attack_rolls_by, Some(RollMode::Disadvantage));
        assert_eq!(condition.attack_rolls_against, Some(RollMode::Advantage));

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
