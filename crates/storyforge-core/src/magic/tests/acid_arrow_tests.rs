//! Acid Arrow branch and slot scaling regressions.

use super::{id, spell};
use crate::{
    ConditionSaveTiming, DiceGroup, SpellDelayedDamage, SpellEffect, SpellEffectApplication,
    SpellUpcastStep, spell_effects_for_cast_level,
};

fn acid_arrow() -> crate::SpellDefinition {
    let acid = id("test.damage.acid");
    let condition = id("test.condition.acid-arrow");
    let damage = |count| SpellEffect::Damage {
        dice: vec![DiceGroup { count, sides: 4 }],
        damage_type: acid.clone(),
        double_damage_to_magic_resistance: false,
    };
    let upcast = || {
        (3..=9)
            .map(|slot_level| SpellUpcastStep {
                slot_level,
                additional_effects: vec![damage(1)],
            })
            .collect()
    };
    let mut spell = spell("test.spell.acid-arrow", 2);
    spell.effects = vec![SpellEffect::RangedSpellAttack {
        on_hit: vec![
            damage(4),
            SpellEffect::ApplyCondition {
                condition,
                rounds: 1,
                ends_on_save: None,
                save_timing: ConditionSaveTiming::EndOfTurn,
                damage_at_target_turn_end: Some(SpellDelayedDamage {
                    dice: vec![DiceGroup { count: 2, sides: 4 }],
                    extra_die_per_slot: Some(4),
                    damage_type: acid.clone(),
                }),
                target_duration_overrides: Vec::new(),
            },
        ],
        on_miss: vec![damage(4)],
        half_damage_on_miss: true,
        merge_upcast_damage_with_base: true,
        on_hit_cantrip_scaling: Vec::new(),
        on_hit_upcast: upcast(),
        on_miss_upcast: upcast(),
        additional_attacks_upcast: Vec::new(),
    }];
    spell
}

#[test]
fn acid_arrow_upcasting_adds_damage_to_each_timing_and_outcome() {
    let spell = acid_arrow();
    assert!(spell.has_valid_effects());

    let base = spell_effects_for_cast_level(&spell, 2, 5).expect("base slot is valid");
    let [
        SpellEffect::RangedSpellAttack {
            on_hit,
            on_miss,
            half_damage_on_miss: true,
            ..
        },
    ] = base.as_slice()
    else {
        panic!("Acid Arrow keeps its typed attack outcomes")
    };
    let [
        SpellEffect::Damage { dice, .. },
        SpellEffect::ApplyCondition {
            damage_at_target_turn_end: Some(delayed),
            ..
        },
    ] = on_hit.as_slice()
    else {
        panic!("a hit records immediate damage and its delayed damage condition")
    };
    assert_eq!(dice, &[DiceGroup { count: 4, sides: 4 }]);
    assert_eq!(delayed.dice, [DiceGroup { count: 2, sides: 4 }]);
    assert_eq!(delayed.extra_die_per_slot, None);
    assert!(matches!(
        on_miss.as_slice(),
        [SpellEffect::Damage { dice, .. }]
            if dice == &[DiceGroup { count: 4, sides: 4 }]
    ));

    let upcast = spell_effects_for_cast_level(&spell, 4, 5).expect("fourth-level slot is valid");
    let [
        SpellEffect::RangedSpellAttack {
            on_hit,
            on_miss,
            half_damage_on_miss: true,
            ..
        },
    ] = upcast.as_slice()
    else {
        panic!("the upcast attack retains its hit and miss outcomes")
    };
    let [
        SpellEffect::Damage { dice, .. },
        SpellEffect::ApplyCondition {
            damage_at_target_turn_end: Some(delayed),
            ..
        },
    ] = on_hit.as_slice()
    else {
        panic!("upcast hit damage stays grouped ahead of its delayed condition")
    };
    assert_eq!(dice, &[DiceGroup { count: 6, sides: 4 }]);
    assert_eq!(delayed.dice, [DiceGroup { count: 4, sides: 4 }]);
    assert!(matches!(
        on_miss.as_slice(),
        [SpellEffect::Damage { dice, .. }]
            if dice == &[DiceGroup { count: 6, sides: 4 }]
    ));
}

#[test]
fn ranged_spell_validation_rejects_non_damage_miss_effects() {
    let mut spell = acid_arrow();
    let SpellEffect::RangedSpellAttack { on_miss, .. } = &mut spell.effects[0] else {
        unreachable!("the fixture contains a ranged attack")
    };
    on_miss.push(SpellEffect::ApplyCondition {
        condition: id("test.condition.poisoned"),
        rounds: 1,
        ends_on_save: None,
        save_timing: ConditionSaveTiming::EndOfTurn,
        damage_at_target_turn_end: None,
        target_duration_overrides: Vec::new(),
    });
    assert!(!spell.has_valid_effects());
}

#[test]
fn ranged_spell_validation_rejects_unmatched_merged_upcast_damage() {
    let mut spell = acid_arrow();
    let SpellEffect::RangedSpellAttack { on_hit_upcast, .. } = &mut spell.effects[0] else {
        unreachable!("the fixture contains a ranged attack")
    };
    let Some(SpellEffect::Damage { damage_type, .. }) = on_hit_upcast
        .first_mut()
        .and_then(|step| step.additional_effects.first_mut())
    else {
        unreachable!("the fixture has a first-level upcast damage die")
    };
    *damage_type = id("test.damage.force");

    assert!(!spell.has_valid_effects());
}

#[test]
fn old_delayed_damage_records_default_slot_scaling_to_none() {
    let old = r#"(dice: [(count: 2, sides: 4)], damage_type: "test.damage.acid")"#;
    let delayed: SpellDelayedDamage =
        ron::from_str(old).expect("previous delayed damage records remain readable");

    assert_eq!(delayed.extra_die_per_slot, None);
}

#[test]
fn old_ranged_attack_applications_default_to_no_miss_snapshot() {
    let old = r#"RangedSpellAttack(roll: (request: (label: "Spell attack", dice: [(count: 1, sides: 20)], modifier: 0, mode: Normal, drop_lowest: 0, drop_highest: 0), dice: [(sides: 20, value: 10, kept: true)], total: 10), target_ac: 13, hit: false, on_hit: [])"#;
    let application: SpellEffectApplication =
        ron::from_str(old).expect("previous ranged attack snapshots remain readable");

    assert!(matches!(
        application,
        SpellEffectApplication::RangedSpellAttack { on_hit, on_miss, .. }
            if on_hit.is_empty() && on_miss.is_empty()
    ));
}
