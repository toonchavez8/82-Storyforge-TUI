//! Source-backed coverage for the 2024 Freezing Sphere catalog entry.

use std::path::Path;

use storyforge_core::{ContentId, DiceGroup, SpellEffect, SpellTargets};

use super::{load_ruleset, validate_ruleset};

#[test]
fn srd2024_freezing_sphere_models_its_immediate_explosion_and_upcast_in_both_packs() {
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
            .find(|spell| spell.id.as_str() == "srd2024.spell.freezing-sphere")
            .expect("Freezing Sphere is present in both 2024 SRD spell catalogs");
        assert_eq!(spell.level, 6);
        assert_eq!(spell.school, "Evocation");
        assert_eq!(
            spell.casting.targets,
            SpellTargets::PointWithin { feet: 300 }
        );
        assert!(!spell.casting.concentration);

        let damage = SpellEffect::Damage {
            dice: vec![DiceGroup {
                count: 10,
                sides: 6,
            }],
            damage_type: ContentId::new("srd2024.damage.cold").expect("valid cold damage ID"),
            double_damage_to_magic_resistance: false,
        };
        assert!(matches!(
            spell.effects.as_slice(),
            [SpellEffect::Area {
                radius_feet: 60,
                effects,
                ..
            }] if matches!(effects.as_slice(), [SpellEffect::SavingThrow {
                ability,
                on_success,
                on_failure,
                half_damage_on_success: true,
                upcast,
            }] if ability.as_str() == "core.ability.constitution"
                && on_success == std::slice::from_ref(&damage)
                && on_failure == &[damage]
                && upcast.len() == 3
                && upcast.iter().enumerate().all(|(index, step)| {
                    step.slot_level == 7 + u8::try_from(index).expect("three slot steps fit")
                        && step.additional_effects == [SpellEffect::Damage {
                            dice: vec![DiceGroup { count: 1, sides: 6 }],
                            damage_type: ContentId::new("srd2024.damage.cold")
                                .expect("valid cold damage ID"),
                            double_damage_to_magic_resistance: false,
                        }]
                }))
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
    }
}
