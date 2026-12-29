//! Source-backed spell and progression coverage for the 2024 Wizard catalog.

use std::path::Path;

use storyforge_core::{ContentId, DiceGroup, SpellEffect, SpellTargets};

use super::{load_ruleset, validate_ruleset};

const PACKS: [&str; 2] = [
    "../../rulesets/dnd-5e-2024-srd",
    "../../campaigns/srd-2024-wizard/ruleset",
];

fn load_pack(path: &str) -> storyforge_core::RulesetCatalog {
    let ruleset = load_ruleset(&Path::new(env!("CARGO_MANIFEST_DIR")).join(path))
        .expect("the 2024 SRD ruleset loads");
    let diagnostics = validate_ruleset(&ruleset);
    assert!(diagnostics.is_empty(), "{diagnostics:#?}");
    ruleset.catalog
}

fn damage(dice: &[(u8, u8)], damage_type: &str) -> SpellEffect {
    SpellEffect::Damage {
        dice: dice
            .iter()
            .map(|(count, sides)| DiceGroup {
                count: *count,
                sides: *sides,
            })
            .collect(),
        damage_type: ContentId::new(format!("srd2024.damage.{damage_type}"))
            .expect("valid damage ID"),
        double_damage_to_magic_resistance: false,
    }
}

#[test]
fn chill_touch_is_a_granted_five_foot_cantrip_with_source_scaling() {
    for path in PACKS {
        let catalog = load_pack(path);
        let spell = catalog
            .spells
            .iter()
            .find(|spell| spell.id.as_str() == "srd2024.spell.chill-touch")
            .expect("Chill Touch is present in both catalogs");

        assert_eq!(spell.level, 0);
        assert_eq!(spell.school, "Necromancy");
        assert!(
            spell
                .description
                .contains("Melee-specific attack interactions")
        );
        assert_eq!(
            spell.casting.targets,
            SpellTargets::VisibleCreatureWithin { feet: 5 }
        );
        assert!(matches!(
            spell.effects.as_slice(),
            [SpellEffect::RangedSpellAttack {
                on_hit,
                on_hit_cantrip_scaling,
                ..
            }] if on_hit == &[damage(&[(1, 10)], "necrotic")]
                && on_hit_cantrip_scaling.iter().map(|scale| scale.character_level).collect::<Vec<_>>() == [5, 11, 17]
                && on_hit_cantrip_scaling.iter().all(|scale| scale.additional_effects == [damage(&[(1, 10)], "necrotic")])
        ));

        let wizard = catalog
            .magic_profiles
            .iter()
            .find(|profile| profile.class_id.as_str() == "srd2024.class.wizard")
            .expect("the Wizard profile exists");
        assert!(
            wizard
                .spell_grants
                .iter()
                .any(|grant| grant.spells.contains(&spell.id))
        );
        assert!(catalog.options.iter().any(|option| {
            option.id.as_str() == "srd2024.option.spell-chill-touch"
                && option
                    .effects
                    .contains(&storyforge_core::AtomicEffect::LearnSpell(spell.id.clone()))
        }));
    }
}

#[test]
fn disintegrate_models_its_dexterity_save_and_failed_save_damage() {
    for path in PACKS {
        let catalog = load_pack(path);
        let spell = catalog
            .spells
            .iter()
            .find(|spell| spell.id.as_str() == "srd2024.spell.disintegrate")
            .expect("Disintegrate is present in both catalogs");

        assert_eq!(spell.level, 6);
        assert_eq!(spell.school, "Transmutation");
        assert_eq!(
            spell.casting.targets,
            SpellTargets::VisibleCreatureWithin { feet: 60 }
        );
        assert!(matches!(
            spell.effects.as_slice(),
            [SpellEffect::SavingThrow {
                ability,
                on_success,
                on_failure,
                half_damage_on_success: false,
                upcast,
            }] if ability.as_str() == "core.ability.dexterity"
                && on_success.is_empty()
                && on_failure == &[damage(&[(10, 6), (40, 1)], "force")]
                && upcast.is_empty()
        ));
    }
}

#[test]
fn finger_of_death_models_its_constitution_save_and_half_damage() {
    for path in PACKS {
        let catalog = load_pack(path);
        let spell = catalog
            .spells
            .iter()
            .find(|spell| spell.id.as_str() == "srd2024.spell.finger-of-death")
            .expect("Finger of Death is present in both catalogs");

        assert_eq!(spell.level, 7);
        assert_eq!(spell.school, "Necromancy");
        assert_eq!(
            spell.casting.targets,
            SpellTargets::VisibleCreatureWithin { feet: 60 }
        );
        assert!(matches!(
            spell.effects.as_slice(),
            [SpellEffect::SavingThrow {
                ability,
                on_success,
                on_failure,
                half_damage_on_success: true,
                upcast,
            }] if ability.as_str() == "core.ability.constitution"
                && on_success == &[damage(&[(7, 8), (30, 1)], "necrotic")]
                && on_failure == on_success
                && upcast.is_empty()
        ));
    }
}

#[test]
fn circle_of_death_models_its_area_save_and_slot_scaling() {
    for path in PACKS {
        let catalog = load_pack(path);
        let spell = catalog
            .spells
            .iter()
            .find(|spell| spell.id.as_str() == "srd2024.spell.circle-of-death")
            .expect("Circle of Death is present in both catalogs");

        assert_eq!(spell.level, 6);
        assert_eq!(spell.school, "Necromancy");
        assert_eq!(
            spell.casting.targets,
            SpellTargets::PointWithin { feet: 150 }
        );
        assert!(matches!(
            spell.effects.as_slice(),
            [SpellEffect::Area {
                radius_feet: 60,
                effects,
                ..
            }] if matches!(effects.as_slice(),
                [SpellEffect::SavingThrow {
                    ability,
                    on_success,
                    on_failure,
                    half_damage_on_success: true,
                    upcast,
                }] if ability.as_str() == "core.ability.constitution"
                    && on_success == &[damage(&[(8, 8)], "necrotic")]
                    && on_failure == on_success
                    && upcast.iter().map(|step| step.slot_level).collect::<Vec<_>>() == [7, 8, 9]
                    && upcast.iter().all(|step| step.additional_effects == [damage(&[(2, 8)], "necrotic")])
                )
        ));
    }
}

#[test]
fn sunbeam_models_concentration_damage_save_and_blindness() {
    for path in PACKS {
        let catalog = load_pack(path);
        let spell = catalog
            .spells
            .iter()
            .find(|spell| spell.id.as_str() == "srd2024.spell.sunbeam")
            .expect("Sunbeam is present in both catalogs");

        assert_eq!(spell.level, 6);
        assert_eq!(spell.school, "Evocation");
        assert!(spell.casting.concentration);
        assert_eq!(
            spell.casting.targets,
            SpellTargets::OpponentWithin { feet: 60 }
        );
        assert!(matches!(
            spell.effects.as_slice(),
            [SpellEffect::SavingThrow {
                ability,
                on_success,
                on_failure,
                half_damage_on_success: true,
                upcast,
            }] if ability.as_str() == "core.ability.constitution"
                && on_success == &[damage(&[(6, 8)], "radiant")]
                && on_failure.first() == Some(&damage(&[(6, 8)], "radiant"))
                && matches!(
                    on_failure.get(1),
                    Some(SpellEffect::ApplyCondition { condition, rounds: 1, .. })
                        if condition.as_str() == "srd2024.condition.sunbeam-blinded"
                )
                && upcast.is_empty()
        ));
    }
}

#[test]
fn wizard_catalog_meets_level_ten_cantrip_and_level_thirteen_spell_counts() {
    for path in PACKS {
        let catalog = load_pack(path);
        let wizard = catalog
            .magic_profiles
            .iter()
            .find(|profile| profile.class_id.as_str() == "srd2024.class.wizard")
            .expect("the Wizard profile exists");
        let wizard_grant = wizard
            .spell_grants
            .iter()
            .find(|grant| grant.source.as_str() == "srd2024.class.wizard")
            .expect("the Wizard spell grant exists");
        let granted = wizard_grant
            .spells
            .iter()
            .filter_map(|id| catalog.spells.iter().find(|spell| &spell.id == id))
            .collect::<Vec<_>>();
        let cantrips = granted.iter().filter(|spell| spell.level == 0).count();
        let leveled = granted.iter().filter(|spell| spell.level > 0).count();
        let level_ten = wizard
            .progression_at(10)
            .expect("level ten progression exists");
        let level_twelve = wizard
            .progression_at(12)
            .expect("level twelve progression exists");
        let level_thirteen = wizard
            .progression_at(13)
            .expect("level thirteen progression exists");
        let max_level = |row: &storyforge_core::ClassMagicProgression| {
            row.slot_maxima
                .iter()
                .rposition(|slots| *slots > 0)
                .and_then(|index| u8::try_from(index + 1).ok())
                .expect("the progression row has spell slots")
        };

        assert_eq!(cantrips, 5);
        assert_eq!(leveled, 32);
        assert_eq!(level_ten.cantrips_known, 5);
        assert_eq!(level_twelve.spells_known, 28);
        assert_eq!(max_level(level_twelve), 6);
        assert_eq!(level_thirteen.spells_known, 30);
        assert_eq!(max_level(level_thirteen), 7);
        assert_eq!(
            granted
                .iter()
                .filter(|spell| spell.level > 6 && spell.level <= max_level(level_thirteen))
                .map(|spell| spell.id.as_str())
                .collect::<Vec<_>>(),
            ["srd2024.spell.finger-of-death"]
        );
        assert_eq!(
            granted
                .iter()
                .filter(|spell| spell.level > 0 && spell.level <= max_level(level_thirteen))
                .count(),
            usize::from(level_thirteen.spells_known)
        );
        assert_eq!(
            granted
                .iter()
                .filter(|spell| spell.level > 0 && spell.level <= max_level(level_twelve))
                .count(),
            29
        );
    }
}
