//! Source-backed targeting and combat limits for three 2024 Wizard spells.

use storyforge_core::{AtomicEffect, ConditionTag, ContentId, SpellEffect, SpellTargets};

use super::super::{load_ruleset, validate_ruleset};

const PACKS: [&str; 2] = [
    "../../rulesets/dnd-5e-2024-srd",
    "../../campaigns/srd-2024-wizard/ruleset",
];

fn load_pack(path: &str) -> storyforge_core::RulesetCatalog {
    let ruleset = load_ruleset(&std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(path))
        .expect("the 2024 SRD ruleset loads");
    let diagnostics = validate_ruleset(&ruleset);
    assert!(diagnostics.is_empty(), "{diagnostics:#?}");
    ruleset.catalog
}

#[test]
fn charm_spells_share_the_source_backed_hostile_response_condition() {
    for path in PACKS {
        let catalog = load_pack(path);
        let person = catalog
            .spells
            .iter()
            .find(|spell| spell.id.as_str() == "srd2024.spell.charm-person")
            .expect("Charm Person is present");
        let monster = catalog
            .spells
            .iter()
            .find(|spell| spell.id.as_str() == "srd2024.spell.charm-monster")
            .expect("Charm Monster is present");

        assert_eq!(person.level, 1);
        assert_eq!(
            person.casting.targets,
            SpellTargets::VisibleHumanoidWithin { feet: 30 }
        );
        assert!(person.casting.save_advantage_if_target_fighting_caster);
        assert_eq!(person.casting.additional_targets_per_slot_above_base, 1);
        assert_eq!(monster.level, 4);
        assert_eq!(
            monster.casting.targets,
            SpellTargets::VisibleCreatureWithin { feet: 30 }
        );
        assert!(monster.casting.save_advantage_if_target_fighting_caster);
        assert_eq!(monster.casting.additional_targets_per_slot_above_base, 1);

        for spell in [person, monster] {
            assert!(matches!(
                spell.effects.as_slice(),
                [SpellEffect::SavingThrow {
                    ability,
                    on_success,
                    on_failure,
                    half_damage_on_success: false,
                    ..
                }] if ability.as_str() == "core.ability.wisdom"
                    && on_success.is_empty()
                    && matches!(on_failure.as_slice(), [SpellEffect::ApplyCondition { condition, rounds: 600, .. }]
                        if condition.as_str() == "srd2024.condition.charmed")
            ));
        }

        let charmed = catalog
            .conditions
            .iter()
            .find(|condition| condition.id.as_str() == "srd2024.condition.charmed")
            .expect("both spells share the Charmed condition");
        assert!(charmed.prevents_hostile_actions);
        assert!(charmed.ends_when_harmed_by_player);
        assert!(charmed.tags.contains(&ConditionTag::Charmed));
        assert!(person.description.contains("Friendly social behavior"));
        assert!(monster.description.contains("later recognition"));

        let wizard = catalog
            .magic_profiles
            .iter()
            .find(|profile| profile.class_id.as_str() == "srd2024.class.wizard")
            .expect("the Wizard profile exists");
        let grant = wizard
            .spell_grants
            .iter()
            .find(|grant| grant.source.as_str() == "srd2024.class.wizard")
            .expect("the Wizard's authored spell grant exists");
        assert!(grant.spells.contains(&person.id));
        assert!(grant.spells.contains(&monster.id));

        let spellbook = catalog
            .creation_categories
            .iter()
            .find(|category| category.id.as_str() == "srd2024.category.spellbook")
            .expect("the starting spellbook category exists");
        assert!(spellbook.options.iter().any(|id| {
            catalog.options.iter().any(|option| {
                option.id == *id
                    && option
                        .effects
                        .contains(&AtomicEffect::LearnSpell(person.id.clone()))
            })
        }));
        let mastery = catalog
            .creation_categories
            .iter()
            .find(|category| category.id.as_str() == "srd2024.category.mastery-1")
            .expect("level-one Spell Mastery choices exist");
        assert!(mastery.options.contains(&person.id));
    }
}

#[test]
fn phantasmal_killer_models_initial_damage_and_its_save_ended_frightened_condition() {
    for path in PACKS {
        let catalog = load_pack(path);
        let spell = catalog
            .spells
            .iter()
            .find(|spell| spell.id.as_str() == "srd2024.spell.phantasmal-killer")
            .expect("Phantasmal Killer is present");

        assert_eq!(spell.level, 4);
        assert_eq!(spell.school, "Illusion");
        assert!(spell.casting.concentration);
        assert_eq!(
            spell.casting.targets,
            SpellTargets::VisibleCreatureWithin { feet: 120 }
        );
        assert!(matches!(
            spell.effects.as_slice(),
            [SpellEffect::SavingThrow {
                ability,
                on_success,
                on_failure,
                half_damage_on_success: true,
                upcast,
            }] if ability.as_str() == "core.ability.wisdom"
                && on_success == on_failure.get(0..1).unwrap_or_default()
                && matches!(on_success.as_slice(), [SpellEffect::Damage { dice, damage_type, .. }]
                    if dice == &[storyforge_core::DiceGroup { count: 4, sides: 10 }]
                        && damage_type.as_str() == "srd2024.damage.psychic")
                && matches!(on_failure.get(1), Some(SpellEffect::ApplyCondition {
                    condition, rounds: 10, ends_on_save: Some(save), save_timing: storyforge_core::ConditionSaveTiming::EndOfTurn, ..
                }) if condition.as_str() == "srd2024.condition.phantasmal-killer"
                    && save.as_str() == "core.ability.wisdom")
                && upcast.is_empty()
        ));
        assert!(spell.description.contains("repeat-save damage"));
        assert!(spell.description.contains("ability-check Disadvantage"));

        let condition = catalog
            .conditions
            .iter()
            .find(|condition| condition.id.as_str() == "srd2024.condition.phantasmal-killer")
            .expect("Phantasmal Killer has a duel condition");
        assert!(condition.tags.contains(&ConditionTag::Frightened));
        assert_eq!(
            condition.attack_rolls_by,
            Some(storyforge_core::RollMode::Disadvantage)
        );
        assert!(
            condition
                .description
                .contains("fear-based movement restrictions")
        );

        let wizard = catalog
            .magic_profiles
            .iter()
            .find(|profile| profile.class_id.as_str() == "srd2024.class.wizard")
            .expect("the Wizard profile exists");
        assert!(
            wizard.spell_grants.iter().any(|grant| {
                grant.source == wizard.class_id && grant.spells.contains(&spell.id)
            })
        );
    }
}

#[test]
fn save_advantage_requires_a_saving_throw_effect() {
    let path = PACKS[0];
    let mut catalog = load_pack(path);
    let charm_id = ContentId::new("srd2024.spell.charm-person").expect("valid spell ID");
    let charm = catalog
        .spells
        .iter_mut()
        .find(|spell| spell.id == charm_id)
        .expect("Charm Person exists");
    charm.effects.clear();
    assert!(!charm.has_valid_effects());
}
