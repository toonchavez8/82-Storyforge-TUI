//! Source-backed catalog checks for the 2024 Hideous Laughter spell.

use std::path::Path;

use storyforge_core::{
    AtomicEffect, ConditionSaveTiming, ConditionTag, RollMode, SpellEffect, SpellTargets,
};

use super::{load_ruleset, validate_ruleset};

#[test]
fn srd2024_hideous_laughter_models_its_condition_and_wizard_choices() {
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
            .find(|spell| spell.id.as_str() == "srd2024.spell.hideous-laughter")
            .expect("Hideous Laughter is in both 2024 SRD spell catalogs");
        assert_eq!(spell.level, 1);
        assert_eq!(spell.school, "Enchantment");
        assert_eq!(
            spell.casting.targets,
            SpellTargets::VisibleCreatureWithin { feet: 30 }
        );
        assert!(spell.casting.concentration);
        assert_eq!(spell.casting.additional_targets_per_slot_above_base, 1);
        assert!(matches!(
            spell.effects.as_slice(),
            [SpellEffect::SavingThrow {
                ability,
                on_success,
                on_failure,
                half_damage_on_success: false,
                upcast,
            }] if ability.as_str() == "core.ability.wisdom"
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
                    }] if condition.as_str() == "srd2024.condition.hideous-laughter"
                        && save.as_str() == "core.ability.wisdom"
                )
        ));

        let condition = ruleset
            .catalog
            .conditions
            .iter()
            .find(|condition| condition.id.as_str() == "srd2024.condition.hideous-laughter")
            .expect("the combined Prone and Incapacitated condition is present");
        assert!(condition.prevents_actions);
        assert!(condition.tags.contains(&ConditionTag::Prone));
        assert!(condition.tags.contains(&ConditionTag::PreventsReactions));
        assert_eq!(condition.attack_rolls_by, Some(RollMode::Disadvantage));

        let wizard = ruleset
            .catalog
            .magic_profiles
            .iter()
            .find(|profile| profile.class_id.as_str() == "srd2024.class.wizard")
            .expect("the Wizard spellcasting profile exists");
        assert!(wizard.spell_grants.iter().any(|grant| {
            grant.source.as_str() == "srd2024.class.wizard" && grant.spells.contains(&spell.id)
        }));

        let spellbook = ruleset
            .catalog
            .creation_categories
            .iter()
            .find(|category| category.id.as_str() == "srd2024.category.spellbook")
            .expect("the initial Wizard spellbook category exists");
        assert!(spellbook.options.iter().any(|id| {
            ruleset.catalog.options.iter().any(|option| {
                option.id == *id
                    && option
                        .effects
                        .contains(&AtomicEffect::LearnSpell(spell.id.clone()))
            })
        }));

        let mastery = ruleset
            .catalog
            .creation_categories
            .iter()
            .find(|category| category.id.as_str() == "srd2024.category.mastery-1")
            .expect("the level-one Spell Mastery category exists");
        assert!(mastery.options.contains(&spell.id));
    }
}
