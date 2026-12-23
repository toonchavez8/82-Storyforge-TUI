use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use crate::{
    Ability, AbilityCheckTag, CharacterAggregate, ContentId, DiceGroup, RollMode, SpellPreparation,
};

mod catalog;
mod classes;
mod conditions;
mod creation;
mod features;
mod foundation;
mod items;
mod sheet;
mod spell_effects;
mod spellcasting;
mod spells;

pub use catalog::*;
pub use classes::*;
pub use conditions::*;
pub use creation::*;
pub use features::*;
pub use foundation::*;
pub use items::*;
pub use sheet::*;
pub use spell_effects::*;
pub use spellcasting::*;
pub(crate) use spells::area_save_shares_damage;
pub use spells::{SpellDefinition, SpellTag};

#[cfg(test)]
mod tests {
    use crate::{ContentId, CreatureSize, DuelCreatureKind, DuelOpponent};

    use super::{
        ConditionDefinition, ExhaustionPenalty, ExhaustionPenaltyEffect, ExhaustionRules,
        SpellCasting, SpellEffect, SpellTargets,
    };

    #[test]
    fn older_spell_casting_payload_defaults_dedication_to_false() {
        let casting: SpellCasting = ron::from_str("(concentration: true)")
            .expect("older spell casting payloads omit dedication");

        assert!(casting.concentration);
        assert!(!casting.dedication);
        assert!(!casting.cantrip_slot_upcast);
        assert!(casting.verbal_component);
    }

    #[test]
    fn spell_casting_can_explicitly_omit_its_verbal_component() {
        let casting: SpellCasting = ron::from_str("(verbal_component: false)")
            .expect("spell casting can declare a nonverbal spell");

        assert!(!casting.verbal_component);
    }

    #[test]
    fn visible_creature_except_undead_checks_kind_visibility_and_range() {
        let targets = SpellTargets::VisibleCreatureExceptUndeadWithin { feet: 90 };
        let opponent = |kind, visible, distance_feet| {
            Some(DuelOpponent {
                kind,
                visible,
                distance_feet,
                hostile: true,
                attracted_to_character: false,
                magical_resistance: false,
                size: None,
                on_ground: None,
                wearing_shoes: None,
            })
        };
        assert!(targets.requires_visible_opponent());
        for kind in [
            DuelCreatureKind::Living,
            DuelCreatureKind::Humanoid,
            DuelCreatureKind::Beast,
            DuelCreatureKind::Construct,
        ] {
            assert!(targets.allows_opponent(opponent(kind, true, 90)));
        }
        assert!(!targets.allows_opponent(opponent(DuelCreatureKind::Undead, true, 30)));
        assert!(!targets.allows_opponent(opponent(DuelCreatureKind::Living, false, 30)));
        assert!(!targets.allows_opponent(opponent(DuelCreatureKind::Living, true, 91)));
        assert!(!targets.allows_opponent(None));
    }

    #[test]
    fn visible_living_targets_include_humanoids_and_exclude_constructs_and_undead() {
        let targets = SpellTargets::VisibleLivingWithin { feet: 30 };
        let opponent = |kind| {
            Some(DuelOpponent {
                kind,
                visible: true,
                distance_feet: 30,
                hostile: true,
                attracted_to_character: false,
                magical_resistance: false,
                size: None,
                on_ground: None,
                wearing_shoes: None,
            })
        };
        for kind in [
            DuelCreatureKind::Living,
            DuelCreatureKind::Humanoid,
            DuelCreatureKind::Beast,
        ] {
            assert!(targets.allows_opponent(opponent(kind)));
        }
        for kind in [DuelCreatureKind::Construct, DuelCreatureKind::Undead] {
            assert!(!targets.allows_opponent(opponent(kind)));
        }
    }

    #[test]
    fn creature_range_without_sight_allows_self_and_checks_distance() {
        let targets = SpellTargets::CreatureWithin { feet: 120 };
        let mut opponent = DuelOpponent {
            kind: DuelCreatureKind::Living,
            distance_feet: 120,
            visible: false,
            hostile: true,
            attracted_to_character: false,
            magical_resistance: false,
            size: None,
            on_ground: None,
            wearing_shoes: None,
        };
        assert!(targets.allows_player());
        assert!(!targets.requires_visible_opponent());
        assert!(targets.allows_opponent(Some(opponent)));
        opponent.distance_feet = 121;
        assert!(!targets.allows_opponent(Some(opponent)));
        assert_eq!(
            targets.extended_range(false),
            Some(SpellTargets::CreatureWithin { feet: 240 })
        );
    }

    #[test]
    fn visible_creature_target_checks_visibility_and_range_without_kind_filter() {
        let targets = SpellTargets::VisibleCreatureWithin { feet: 5 };
        assert!(targets.requires_visible_opponent());

        for kind in [
            DuelCreatureKind::Living,
            DuelCreatureKind::Beast,
            DuelCreatureKind::Undead,
            DuelCreatureKind::Construct,
        ] {
            assert!(targets.allows_opponent(Some(DuelOpponent {
                kind,
                distance_feet: 5,
                visible: true,
                hostile: true,
                attracted_to_character: false,
                magical_resistance: false,
                size: None,
                on_ground: None,
                wearing_shoes: None,
            })));
        }

        assert!(!targets.allows_opponent(None));
        assert!(!targets.allows_opponent(Some(DuelOpponent {
            magical_resistance: false,
            size: None,
            on_ground: None,
            kind: DuelCreatureKind::Living,
            distance_feet: 5,
            visible: false,
            hostile: true,
            attracted_to_character: false,
            wearing_shoes: None,
        })));
        assert!(!targets.allows_opponent(Some(DuelOpponent {
            magical_resistance: false,
            size: None,
            on_ground: None,
            kind: DuelCreatureKind::Living,
            distance_feet: 6,
            visible: true,
            hostile: true,
            attracted_to_character: false,
            wearing_shoes: None,
        })));
        assert!(!SpellTargets::OpponentWithin { feet: 5 }.requires_visible_opponent());
    }

    #[test]
    fn visible_creature_range_can_increase_by_slot_above_the_spell_level() {
        let targets = SpellTargets::VisibleCreatureWithinRangeBySlot {
            base_feet: 60,
            base_slot_level: 0,
            feet_per_slot_above_base: 5,
        };
        let opponent = |distance_feet, visible| {
            Some(DuelOpponent {
                kind: DuelCreatureKind::Living,
                distance_feet,
                visible,
                hostile: true,
                attracted_to_character: false,
                magical_resistance: false,
                size: None,
                on_ground: None,
                wearing_shoes: None,
            })
        };

        assert!(targets.requires_visible_opponent());
        assert!(!targets.allows_player());
        assert!(targets.allows_opponent_at_level(opponent(60, true), 0));
        assert!(!targets.allows_opponent_at_level(opponent(61, true), 0));
        assert!(targets.allows_opponent_at_level(opponent(65, true), 1));
        assert!(!targets.allows_opponent_at_level(opponent(66, true), 1));
        assert!(!targets.allows_opponent_at_level(opponent(60, false), 0));
        assert!(targets.has_valid_range_upcast(0));
        assert!(!targets.has_valid_range_upcast(1));
        assert!(
            !SpellTargets::VisibleCreatureWithinRangeBySlot {
                base_feet: u16::MAX,
                base_slot_level: 0,
                feet_per_slot_above_base: u16::MAX,
            }
            .has_valid_range_upcast(0)
        );
    }

    #[test]
    fn self_only_spell_targets_the_caster_and_never_a_duel_opponent() {
        let targets = SpellTargets::SelfOnly;

        assert!(targets.allows_player());
        assert!(!targets.allows_opponent(None));
        assert!(!targets.allows_opponent(Some(DuelOpponent {
            kind: DuelCreatureKind::Living,
            distance_feet: 5,
            visible: true,
            hostile: true,
            attracted_to_character: false,
            magical_resistance: false,
            size: None,
            on_ground: None,
            wearing_shoes: None,
        })));
    }

    #[test]
    fn being_or_beast_targeting_enforces_range_kind_and_upcast_level() {
        let targets = SpellTargets::BeingOrBeastWithin {
            feet: 60,
            beasts_from_slot: 3,
        };
        let opponent = |kind, distance_feet| {
            Some(DuelOpponent {
                kind,
                distance_feet,
                visible: true,
                hostile: true,
                attracted_to_character: false,
                magical_resistance: false,
                size: None,
                on_ground: None,
                wearing_shoes: None,
            })
        };

        assert!(targets.allows_opponent_at_level(opponent(DuelCreatureKind::Living, 60), 1));
        assert!(!targets.allows_opponent_at_level(opponent(DuelCreatureKind::Beast, 60), 2));
        assert!(targets.allows_opponent_at_level(opponent(DuelCreatureKind::Beast, 60), 3));
        assert!(!targets.allows_opponent_at_level(opponent(DuelCreatureKind::Beast, 61), 3));
        assert!(!targets.allows_opponent_at_level(opponent(DuelCreatureKind::Undead, 30), 9));
        assert!(!targets.allows_opponent_at_level(opponent(DuelCreatureKind::Construct, 30), 9));
    }

    #[test]
    fn size_restricted_target_requires_known_grounded_visible_in_range_opponent() {
        let targets = SpellTargets::VisibleGroundedOpponentAtMostSizeWithin {
            feet: 60,
            maximum_size: CreatureSize::Large,
        };
        let opponent = |size, on_ground, visible, distance_feet| {
            Some(DuelOpponent {
                kind: DuelCreatureKind::Living,
                distance_feet,
                visible,
                hostile: true,
                attracted_to_character: false,
                magical_resistance: false,
                size,
                on_ground,
                wearing_shoes: None,
            })
        };

        for size in [
            CreatureSize::Tiny,
            CreatureSize::Small,
            CreatureSize::Medium,
            CreatureSize::Large,
        ] {
            assert!(targets.allows_opponent(opponent(Some(size), Some(true), true, 60)));
        }
        assert!(!targets.allows_opponent(opponent(Some(CreatureSize::Huge), Some(true), true, 60)));
        assert!(!targets.allows_opponent(opponent(None, Some(true), true, 60)));
        assert!(!targets.allows_opponent(opponent(Some(CreatureSize::Medium), None, true, 60)));
        assert!(!targets.allows_opponent(opponent(
            Some(CreatureSize::Medium),
            Some(false),
            true,
            60
        )));
        assert!(!targets.allows_opponent(opponent(
            Some(CreatureSize::Medium),
            Some(true),
            false,
            60
        )));
        assert!(!targets.allows_opponent(opponent(
            Some(CreatureSize::Medium),
            Some(true),
            true,
            61
        )));
    }

    #[test]
    fn slot_based_size_target_expands_one_category_per_slot_and_caps_at_gargantuan() {
        let targets = SpellTargets::VisibleCreatureWithinSizeBySlot {
            feet: 30,
            base_slot_level: 1,
            base_maximum_size: CreatureSize::Medium,
            size_increases_per_slot_above: 1,
        };
        let opponent = |size| {
            Some(DuelOpponent {
                kind: DuelCreatureKind::Living,
                distance_feet: 30,
                visible: true,
                hostile: true,
                attracted_to_character: false,
                magical_resistance: false,
                size,
                on_ground: None,
                wearing_shoes: None,
            })
        };

        for (slot_level, maximum_size) in [
            (1, CreatureSize::Medium),
            (2, CreatureSize::Large),
            (3, CreatureSize::Huge),
            (4, CreatureSize::Gargantuan),
            (9, CreatureSize::Gargantuan),
        ] {
            assert_eq!(
                targets.maximum_size_at_level(slot_level),
                Some(maximum_size)
            );
            assert!(targets.allows_opponent_at_level(opponent(Some(maximum_size)), slot_level));
        }
        assert!(!targets.allows_opponent_at_level(opponent(Some(CreatureSize::Large)), 1));
        assert!(!targets.allows_opponent_at_level(opponent(None), 9));
        assert!(targets.has_valid_size_upcast(1));
        assert!(!targets.has_valid_size_upcast(2));
    }

    #[test]
    fn shoe_targeting_requires_visible_in_range_authored_shoe_status() {
        let targets = SpellTargets::VisibleCreatureWearingShoesWithin { feet: 90 };
        let opponent = |visible, distance_feet, wearing_shoes| {
            Some(DuelOpponent {
                kind: DuelCreatureKind::Living,
                distance_feet,
                visible,
                hostile: true,
                attracted_to_character: false,
                magical_resistance: false,
                size: None,
                on_ground: None,
                wearing_shoes,
            })
        };

        assert!(targets.allows_opponent(opponent(true, 90, Some(true))));
        assert!(!targets.allows_opponent(opponent(true, 90, None)));
        assert!(!targets.allows_opponent(opponent(true, 90, Some(false))));
        assert!(!targets.allows_opponent(opponent(false, 90, Some(true))));
        assert!(!targets.allows_opponent(opponent(true, 91, Some(true))));
        assert!(!targets.allows_player());
    }

    #[test]
    fn save_margin_condition_is_valid_only_in_a_failed_save_branch() {
        let condition = |rounds| SpellEffect::ApplyCondition {
            condition: ContentId::new("test.condition.prone").unwrap(),
            rounds,
            ends_on_save: None,
            save_timing: crate::ConditionSaveTiming::EndOfTurn,
            damage_at_target_turn_end: None,
            target_duration_overrides: Vec::new(),
        };
        let margin_effect = |minimum_failure_by| SpellEffect::ApplyConditionOnSaveFailureBy {
            minimum_failure_by,
            effect: Box::new(condition(10)),
        };
        let spell = |on_success, on_failure| crate::SpellDefinition {
            id: ContentId::new("test.spell.margin").unwrap(),
            title: "Margin test".to_owned(),
            level: 1,
            school: "Jinxes".to_owned(),
            tags: Vec::new(),
            description: "test".to_owned(),
            ritual: false,
            casting: SpellCasting::default(),
            effects: vec![SpellEffect::SavingThrow {
                ability: ContentId::new("core.ability.dexterity").unwrap(),
                on_success,
                on_failure,
                half_damage_on_success: false,
                upcast: Vec::new(),
            }],
            cantrip_scaling: Vec::new(),
            upcast: Vec::new(),
        };

        assert!(spell(Vec::new(), vec![margin_effect(5)]).has_valid_effects());
        assert!(!spell(vec![margin_effect(5)], Vec::new()).has_valid_effects());
        assert!(!spell(Vec::new(), vec![margin_effect(0)]).has_valid_effects());
    }

    #[test]
    fn old_condition_payload_defaults_to_no_automatic_save_failures() {
        let condition: ConditionDefinition = ron::from_str(
            r#"(id: "test.condition.old", title: "Old", description: "Previously supported.", prevents_actions: true, attack_rolls_against: Some(Advantage), attack_rolls_by: None, armor_class_bonus: Some(5))"#,
        )
        .expect("older condition definitions should remain readable");

        assert!(!condition.prevents_hostile_actions);
        assert!(!condition.ends_when_harmed_by_player);
        assert!(condition.auto_fail_saves.is_empty());
        assert!(condition.disadvantage_on_saves.is_empty());
        assert!(condition.tags.is_empty());
        assert!(condition.saving_throw_advantage_against.is_empty());
        assert_eq!(condition.armor_class_modifier, Some(5));
        assert!(condition.saving_throw_modifiers.is_empty());
    }

    #[test]
    fn old_ability_healing_payload_defaults_new_rule_fields() {
        let effect: SpellEffect = ron::from_str(
            "CastingAbilityHealing(dice: [(count: 2, sides: 4)], extra_die_per_slot: Some(4))",
        )
        .expect("older spell effects omit the new rule fields");

        assert!(matches!(
            effect,
            SpellEffect::CastingAbilityHealing {
                dice,
                extra_die_per_slot: Some(4),
                ability_modifier_multiplier: 1,
                target_hp_at_most_percent: None,
            } if dice == [crate::DiceGroup { count: 2, sides: 4 }]
        ));
    }

    #[test]
    fn old_knockback_payload_defaults_to_no_upcast_distance() {
        let effect: SpellEffect =
            ron::from_str("Knockback(base_feet: 5, casting_modifier_multiplier: 5)")
                .expect("older knockback effects omit the upcast distance field");

        assert!(matches!(
            effect,
            SpellEffect::Knockback {
                base_feet: 5,
                casting_modifier_multiplier: 5,
                feet_per_spell_level_above_base: 0,
                allow_held_object_target: false,
                contest_strength_modifier: None,
            }
        ));
    }

    #[test]
    fn pull_effect_requires_positive_distance_and_safe_upcast_range() {
        let effect = SpellEffect::PullTogether {
            base_feet_per_actor: 10,
            feet_per_slot_above_base: 5,
            mode: crate::PullMode::BothOrAvailable,
        };
        assert!(super::spells::valid_spell_effect(&effect, 0));
        assert!(!super::spells::valid_spell_effect(
            &SpellEffect::PullTogether {
                base_feet_per_actor: 0,
                feet_per_slot_above_base: 5,
                mode: crate::PullMode::BothOrAvailable,
            },
            0
        ));
        assert!(!super::spells::valid_spell_effect(
            &SpellEffect::PullTogether {
                base_feet_per_actor: u16::MAX,
                feet_per_slot_above_base: 1,
                mode: crate::PullMode::BothOrAvailable,
            },
            0
        ));
    }

    #[test]
    fn old_damage_and_condition_effects_default_new_spell_fields() {
        let damage: SpellEffect = ron::from_str(
            "Damage(dice: [(count: 1, sides: 6)], damage_type: \"test.damage.force\")",
        )
        .expect("older damage effects omit the magic-resistance multiplier");
        assert!(matches!(
            damage,
            SpellEffect::Damage {
                double_damage_to_magic_resistance: false,
                ..
            }
        ));

        let condition: SpellEffect =
            ron::from_str("ApplyCondition(condition: \"test.condition.blinded\", rounds: 10)")
                .expect("older condition effects omit their save-ending ability");
        assert!(matches!(
            condition,
            SpellEffect::ApplyCondition {
                ends_on_save: None,
                save_timing: crate::ConditionSaveTiming::EndOfTurn,
                target_duration_overrides,
                ..
            }
            if target_duration_overrides.is_empty()
        ));
    }

    #[test]
    fn condition_duration_overrides_must_be_positive_and_unique_per_creature_kind() {
        let mut effect = SpellEffect::ApplyCondition {
            condition: ContentId::new("test.condition.unconscious").unwrap(),
            rounds: 4_800,
            ends_on_save: None,
            save_timing: crate::ConditionSaveTiming::EndOfTurn,
            damage_at_target_turn_end: None,
            target_duration_overrides: vec![crate::SpellConditionDurationOverride {
                target_kind: DuelCreatureKind::Beast,
                rounds: 100,
            }],
        };

        assert!(super::spells::valid_spell_effect(&effect, 2));
        let SpellEffect::ApplyCondition {
            target_duration_overrides,
            ..
        } = &mut effect
        else {
            unreachable!("the test builds a condition effect");
        };
        target_duration_overrides.push(crate::SpellConditionDurationOverride {
            target_kind: DuelCreatureKind::Beast,
            rounds: 600,
        });
        let _ = target_duration_overrides;
        assert!(!super::spells::valid_spell_effect(&effect, 2));
        let SpellEffect::ApplyCondition {
            target_duration_overrides,
            ..
        } = &mut effect
        else {
            unreachable!("the test builds a condition effect");
        };
        target_duration_overrides.pop();
        target_duration_overrides[0].rounds = 0;
        let _ = target_duration_overrides;
        assert!(!super::spells::valid_spell_effect(&effect, 2));
    }

    #[test]
    fn spell_save_disadvantage_kinds_require_a_save_and_unique_kinds() {
        let mut spell = crate::SpellDefinition {
            id: ContentId::new("test.spell.sunburst").unwrap(),
            title: "Sunburst".to_owned(),
            level: 8,
            school: "Evocation".to_owned(),
            tags: Vec::new(),
            description: "A creature makes a save.".to_owned(),
            ritual: false,
            casting: SpellCasting::default(),
            effects: vec![SpellEffect::SavingThrow {
                ability: ContentId::new("core.ability.constitution").unwrap(),
                on_success: Vec::new(),
                on_failure: vec![SpellEffect::Damage {
                    dice: vec![crate::DiceGroup { count: 1, sides: 6 }],
                    damage_type: ContentId::new("test.damage.radiant").unwrap(),
                    double_damage_to_magic_resistance: false,
                }],
                half_damage_on_success: false,
                upcast: Vec::new(),
            }],
            cantrip_scaling: Vec::new(),
            upcast: Vec::new(),
        };
        spell.casting.save_disadvantage_for_kinds =
            vec![DuelCreatureKind::Undead, DuelCreatureKind::Ooze];
        assert!(spell.has_valid_effects());
        spell
            .casting
            .save_disadvantage_for_kinds
            .push(DuelCreatureKind::Ooze);
        assert!(!spell.has_valid_effects());
        spell.casting.save_disadvantage_for_kinds.pop();
        spell.casting.save_disadvantage_for = Some(DuelCreatureKind::Undead);
        assert!(!spell.has_valid_effects());
        spell.casting.save_disadvantage_for = None;
        spell.effects.clear();
        assert!(!spell.has_valid_effects());
    }

    #[test]
    fn area_saves_allow_conditions_after_shared_failure_damage() {
        let damage = |kind: &str| SpellEffect::Damage {
            dice: vec![crate::DiceGroup { count: 2, sides: 6 }],
            damage_type: ContentId::new(kind).unwrap(),
            double_damage_to_magic_resistance: false,
        };
        let condition = |rounds| SpellEffect::ApplyCondition {
            condition: ContentId::new("test.condition.blinded").unwrap(),
            rounds,
            ends_on_save: Some(ContentId::new("test.ability.constitution").unwrap()),
            save_timing: crate::ConditionSaveTiming::EndOfTurn,
            damage_at_target_turn_end: None,
            target_duration_overrides: Vec::new(),
        };
        let area = |failure| SpellEffect::Area {
            radius_feet: 60,
            radius_feet_per_slot_above: 0,
            push_non_center_on_failure_feet: None,
            effects: vec![SpellEffect::SavingThrow {
                ability: ContentId::new("test.ability.constitution").unwrap(),
                on_success: vec![damage("test.damage.radiant")],
                on_failure: failure,
                half_damage_on_success: true,
                upcast: Vec::new(),
            }],
        };
        assert!(super::spells::valid_spell_effect(
            &area(vec![damage("test.damage.radiant"), condition(10)]),
            8
        ));
        for failure in [
            vec![damage("test.damage.fire"), condition(10)],
            vec![damage("test.damage.radiant"), damage("test.damage.radiant")],
            vec![damage("test.damage.radiant"), condition(0)],
        ] {
            assert!(!super::spells::valid_spell_effect(&area(failure), 8));
        }
        let success = vec![damage("test.damage.radiant"), damage("test.damage.cold")];
        let mut failure = success.clone();
        failure.push(condition(10));
        assert!(super::area_save_shares_damage(&success, &failure));
        failure.swap(0, 1);
        assert!(!super::area_save_shares_damage(&success, &failure));
    }

    #[test]
    fn old_saving_throw_payload_defaults_upcast_steps() {
        let effect: SpellEffect = ron::from_str(
            "SavingThrow(ability: \"test.ability.strength\", on_success: [Damage(dice: [(count: 5, sides: 8)], damage_type: \"test.damage.bludgeoning\")], on_failure: [Damage(dice: [(count: 5, sides: 8)], damage_type: \"test.damage.bludgeoning\")], half_damage_on_success: true)",
        )
        .expect("older save effects omit the new upcast field");

        assert!(matches!(
            effect,
            SpellEffect::SavingThrow {
                half_damage_on_success: true,
                upcast,
                ..
            } if upcast.is_empty()
        ));
    }

    #[test]
    fn old_dispel_spell_payload_defaults_optional_school_and_success_feature() {
        let effect: SpellEffect =
            ron::from_str("DispelSpell(automatic_spell_level: 2, excludes_transfiguration: true)")
                .expect("older dispel effects omit the optional feature reference");

        assert!(matches!(
            effect,
            SpellEffect::DispelSpell {
                automatic_spell_level: 2,
                excludes_transfiguration: true,
                required_school: None,
                automatic_success_feature: None,
            }
        ));
    }

    #[test]
    fn capto_protection_requires_a_positive_duel_duration() {
        assert!(super::spells::valid_spell_effect(
            &SpellEffect::ProtectHeldObjectAgainstDisarm { rounds: 100 },
            0
        ));
        assert!(!super::spells::valid_spell_effect(
            &SpellEffect::ProtectHeldObjectAgainstDisarm { rounds: 0 },
            0
        ));
    }

    #[test]
    fn classic_exhaustion_penalties_accumulate_at_their_thresholds() {
        let rules = ExhaustionRules {
            maximum_level: 6,
            death_level: 6,
            long_rest_recovery_levels: 1,
            long_rest_requires_food_and_drink: true,
            penalties: vec![
                ExhaustionPenalty {
                    minimum_level: 1,
                    effect: ExhaustionPenaltyEffect::DisadvantageOnAbilityChecks,
                },
                ExhaustionPenalty {
                    minimum_level: 2,
                    effect: ExhaustionPenaltyEffect::HalveSpeed,
                },
                ExhaustionPenalty {
                    minimum_level: 3,
                    effect: ExhaustionPenaltyEffect::DisadvantageOnAttacksAndSaves,
                },
                ExhaustionPenalty {
                    minimum_level: 4,
                    effect: ExhaustionPenaltyEffect::HalveMaximumHitPoints,
                },
                ExhaustionPenalty {
                    minimum_level: 5,
                    effect: ExhaustionPenaltyEffect::SpeedZero,
                },
            ],
        };

        let level_one = rules.effects_at_level(1);
        assert!(level_one.ability_check_disadvantage);
        assert!(!level_one.speed_halved);
        assert!(!level_one.attack_and_save_disadvantage);

        let level_two = rules.effects_at_level(2);
        assert!(level_two.speed_halved);
        assert!(!level_two.speed_zero);
        assert!(!level_two.attack_and_save_disadvantage);

        let level_three = rules.effects_at_level(3);
        assert!(level_three.ability_check_disadvantage);
        assert!(level_three.speed_halved);
        assert!(level_three.attack_and_save_disadvantage);
        assert!(!level_three.maximum_hit_points_halved);
        assert!(!level_three.dead);

        let level_four = rules.effects_at_level(4);
        assert!(level_four.maximum_hit_points_halved);
        assert!(!level_four.speed_zero);
        assert_eq!(rules.maximum_hit_points_at_level(3, 123), 123);
        assert_eq!(rules.maximum_hit_points_at_level(4, 123), 61);

        let level_five = rules.effects_at_level(5);
        assert!(level_five.maximum_hit_points_halved);
        assert!(level_five.speed_zero);
        assert!(!level_five.dead);
        assert!(rules.effects_at_level(6).dead);
    }

    #[test]
    fn revised_exhaustion_penalties_scale_with_each_level() {
        let rules = ExhaustionRules {
            maximum_level: 6,
            death_level: 6,
            long_rest_recovery_levels: 1,
            long_rest_requires_food_and_drink: false,
            penalties: vec![
                ExhaustionPenalty {
                    minimum_level: 1,
                    effect: ExhaustionPenaltyEffect::D20TestPenaltyPerLevel { points: 2 },
                },
                ExhaustionPenalty {
                    minimum_level: 1,
                    effect: ExhaustionPenaltyEffect::SpeedReductionPerLevel { feet: 5 },
                },
            ],
        };

        let level_three = rules.effects_at_level(3);
        assert_eq!(level_three.d20_test_penalty, 6);
        assert_eq!(level_three.speed_reduction_feet, 15);
        assert!(rules.effects_at_level(6).dead);
    }
}
