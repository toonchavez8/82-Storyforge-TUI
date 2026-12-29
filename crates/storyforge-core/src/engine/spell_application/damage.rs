//! Validate dice, damage, and healing snapshots.

use super::super::{
    CombatTarget, DiceRoll, GameState, RulesetCatalog, SpellCastSource, SpellDamageApplication,
    SpellEffect, SpellEffectApplication, apply_combat_damage, clear_player_harmed_conditions,
    condition_grants_spell_damage_immunity, healing_ability_modifier, set_target_hit_points,
    spell_damage_adjustments, spell_damage_feature_dice, spell_healing_feature_bonus,
    spellcasting_ability_modifier, target_hit_points, validate_effect_roll,
    validate_target_hp_threshold,
};

pub(in crate::engine) fn validate_attack_roll(
    roll: &DiceRoll,
    modifier: i16,
    mode: crate::RollMode,
) -> Result<(), String> {
    let expected_dice = [crate::DiceGroup {
        count: 1,
        sides: 20,
    }];
    let expected_count = if mode == crate::RollMode::Normal {
        1
    } else {
        2
    };
    let kept_count = roll.dice.iter().filter(|die| die.kept).count();
    let faces_are_valid = roll.dice.len() == expected_count
        && roll
            .dice
            .iter()
            .all(|die| die.sides == 20 && (1..=20).contains(&die.value))
        && match mode {
            crate::RollMode::Normal => kept_count == 1 && roll.dice[0].kept,
            crate::RollMode::Advantage => {
                kept_count == 1
                    && roll
                        .dice
                        .iter()
                        .find(|die| die.kept)
                        .zip(roll.dice.iter().find(|die| !die.kept))
                        .is_some_and(|(kept, dropped)| kept.value >= dropped.value)
            }
            crate::RollMode::Disadvantage => {
                kept_count == 1
                    && roll
                        .dice
                        .iter()
                        .find(|die| die.kept)
                        .zip(roll.dice.iter().find(|die| !die.kept))
                        .is_some_and(|(kept, dropped)| kept.value <= dropped.value)
            }
        };
    if !faces_are_valid
        || roll.request.dice != expected_dice
        || roll.request.modifier != modifier
        || roll.request.mode != mode
        || roll.request.drop_lowest != 0
        || roll.request.drop_highest != 0
    {
        return Err("spell attack roll does not match its rules and dice".to_owned());
    }
    let total = roll
        .dice
        .iter()
        .filter(|die| die.kept)
        .try_fold(i32::from(modifier), |sum, die| {
            sum.checked_add(i32::from(die.value))
        })
        .ok_or_else(|| "spell attack total exceeds the supported range".to_owned())?;
    if i32::from(roll.total) != total {
        return Err("spell attack total does not match its dice".to_owned());
    }
    Ok(())
}

pub(in crate::engine) fn validate_spell_damage_roll(
    roll: &crate::DiceRoll,
    base_dice: &[crate::DiceGroup],
    bonus_dice: &[crate::DiceGroup],
    modifier: i16,
) -> Result<(), String> {
    let mut expected_dice = base_dice.to_vec();
    expected_dice.extend(bonus_dice.iter().copied());
    validate_effect_roll(roll, &expected_dice, modifier)
}

pub(in crate::engine) fn validate_spell_damage_bonus_dice(
    state: &GameState,
    ruleset_catalog: &RulesetCatalog,
    bonus_dice: &[crate::DiceGroup],
) -> Result<(), String> {
    let configured = spell_damage_feature_dice(state, ruleset_catalog);
    if !bonus_dice.is_empty() && bonus_dice != configured.as_slice() {
        return Err("spell damage bonus dice do not match the active feature".to_owned());
    }
    Ok(())
}

pub(in crate::engine) fn damage_after_typed_adjustments(
    rolled_damage: i32,
    damage_multiplier: u8,
    half_damage: bool,
    damage_resisted: bool,
    damage_immune: bool,
) -> i32 {
    if damage_immune {
        return 0;
    }
    let base_damage = rolled_damage.max(0);
    let after_save = if half_damage {
        base_damage / 2
    } else {
        base_damage
    };
    let multiplied = after_save.saturating_mul(i32::from(damage_multiplier));
    if damage_resisted {
        multiplied / 2
    } else {
        multiplied
    }
}

#[expect(
    clippy::too_many_lines,
    reason = "typed damage replay validates target, resistance, vulnerability, immunity, and HP snapshots together"
)]
pub(in crate::engine) fn apply_damage_spell_effect(
    state: &mut GameState,
    ruleset_catalog: &RulesetCatalog,
    target: CombatTarget,
    effect: &SpellEffect,
    application: &SpellEffectApplication,
    damage_application: SpellDamageApplication,
    cast_source: SpellCastSource<'_>,
) -> Result<(), String> {
    let (dice, damage_type, double_damage_to_magic_resistance, modifier) = match effect {
        SpellEffect::Damage {
            dice,
            damage_type,
            double_damage_to_magic_resistance,
        } => (
            dice.as_slice(),
            damage_type,
            *double_damage_to_magic_resistance,
            0,
        ),
        SpellEffect::CastingAbilityDamage {
            dice,
            damage_type,
            ability_modifier_multiplier,
            double_damage_to_magic_resistance,
        } => {
            let modifier = cast_source
                .casting_ability_modifier_override
                .map_or_else(|| spellcasting_ability_modifier(state, ruleset_catalog), Ok)?
                .checked_mul(i16::from(*ability_modifier_multiplier))
                .ok_or_else(|| "spell damage modifier exceeds the supported range".to_owned())?;
            (
                dice.as_slice(),
                damage_type,
                *double_damage_to_magic_resistance,
                modifier,
            )
        }
        _ => return Err("spell damage application does not match its typed effect".to_owned()),
    };
    let SpellEffectApplication::Damage {
        target: actual_target,
        damage_type: actual_type,
        roll,
        bonus_dice,
        damage_multiplier: actual_multiplier,
        half_damage: actual_half_damage,
        damage_resisted: actual_damage_resisted,
        damage_vulnerable: actual_damage_vulnerable,
        damage_immune: actual_damage_immune,
        previous_hit_points,
        current_hit_points,
        concentration_save,
    } = application
    else {
        return Err("spell damage application does not match its typed effect".to_owned());
    };
    if target != *actual_target
        || damage_type != actual_type
        || damage_application.half_damage != *actual_half_damage
    {
        return Err("spell damage application targets a different combatant or type".to_owned());
    }
    validate_spell_damage_bonus_dice(state, ruleset_catalog, bonus_dice)?;
    validate_spell_damage_roll(roll, dice, bonus_dice, modifier)?;
    let defenses = spell_damage_adjustments(
        state,
        ruleset_catalog,
        target,
        damage_type,
        double_damage_to_magic_resistance,
    );
    let spell_immune = condition_grants_spell_damage_immunity(
        state,
        ruleset_catalog,
        target,
        cast_source.spell,
        damage_type,
    );
    let damage_immune = defenses.immune || spell_immune;
    let expected_multiplier = if damage_immune {
        0
    } else {
        damage_application
            .damage_multiplier_override
            .unwrap_or(defenses.multiplier)
    };
    if *actual_multiplier != expected_multiplier {
        return Err("spell damage multiplier does not match the target's traits".to_owned());
    }
    if *actual_damage_resisted != defenses.resisted {
        return Err("spell damage resistance does not match the target's defenses".to_owned());
    }
    if *actual_damage_vulnerable != defenses.vulnerable {
        return Err("spell damage vulnerability does not match the target's defenses".to_owned());
    }
    if *actual_damage_immune != damage_immune {
        return Err("spell damage immunity does not match the target's defenses".to_owned());
    }
    let (current, _) = target_hit_points(state, ruleset_catalog, target)?;
    let damage = damage_after_typed_adjustments(
        i32::from(roll.total),
        expected_multiplier,
        damage_application.half_damage,
        defenses.resisted,
        damage_immune,
    );
    let expected = current.saturating_sub(damage).max(0);
    if current != *previous_hit_points || expected != *current_hit_points {
        return Err("spell damage snapshot does not match the current target".to_owned());
    }
    apply_combat_damage(
        state,
        ruleset_catalog,
        target,
        damage,
        *current_hit_points,
        concentration_save.as_deref(),
    )?;
    if matches!(
        target,
        CombatTarget::Enemy | CombatTarget::AdditionalOpponent(_)
    ) && damage > 0
        && let Some(combat) = state.combat.as_mut()
    {
        clear_player_harmed_conditions(
            &mut combat.conditions,
            ruleset_catalog,
            &combat.setup,
            target,
            None,
        );
    }
    Ok(())
}

pub(in crate::engine) fn validate_forceful_magic_bonus_order(
    applications: &[SpellEffectApplication],
    configured_bonus_dice: &[crate::DiceGroup],
) -> Result<(), String> {
    let mut bonus_pending = !configured_bonus_dice.is_empty();
    for application in applications {
        validate_forceful_magic_bonus_application(
            application,
            configured_bonus_dice,
            &mut bonus_pending,
        )?;
    }
    Ok(())
}

pub(in crate::engine) fn validate_forceful_magic_bonus_application(
    application: &SpellEffectApplication,
    configured_bonus_dice: &[crate::DiceGroup],
    bonus_pending: &mut bool,
) -> Result<(), String> {
    match application {
        SpellEffectApplication::Damage { bonus_dice, .. } => {
            let expected = if *bonus_pending {
                configured_bonus_dice
            } else {
                &[]
            };
            if bonus_dice != expected {
                return Err("spell damage bonus is missing or applied more than once".to_owned());
            }
            *bonus_pending = false;
        }
        SpellEffectApplication::RangedSpellAttack { on_hit, .. }
        | SpellEffectApplication::SavingThrow {
            effects: on_hit, ..
        }
        | SpellEffectApplication::SavingThrowAutomaticallySucceeded {
            effects: on_hit, ..
        } => {
            for nested in on_hit {
                validate_forceful_magic_bonus_application(
                    nested,
                    configured_bonus_dice,
                    bonus_pending,
                )?;
            }
        }
        SpellEffectApplication::Area { targets, .. } => {
            let mut damage_bonuses = Vec::new();
            for target in targets {
                for nested in &target.effects {
                    collect_spell_damage_bonus_markers(nested, &mut damage_bonuses);
                }
            }
            if !damage_bonuses.is_empty() {
                let expected = if *bonus_pending {
                    configured_bonus_dice
                } else {
                    &[]
                };
                if damage_bonuses.iter().any(|bonus| *bonus != expected) {
                    return Err("area spell damage bonus does not match its shared roll".to_owned());
                }
                *bonus_pending = false;
            }
        }
        _ => {}
    }
    Ok(())
}

pub(in crate::engine) fn collect_spell_damage_bonus_markers<'a>(
    application: &'a SpellEffectApplication,
    markers: &mut Vec<&'a [crate::DiceGroup]>,
) {
    match application {
        SpellEffectApplication::Damage { bonus_dice, .. } => markers.push(bonus_dice),
        SpellEffectApplication::RangedSpellAttack { on_hit, .. }
        | SpellEffectApplication::SavingThrow {
            effects: on_hit, ..
        }
        | SpellEffectApplication::SavingThrowAutomaticallySucceeded {
            effects: on_hit, ..
        } => {
            for nested in on_hit {
                collect_spell_damage_bonus_markers(nested, markers);
            }
        }
        SpellEffectApplication::Area { targets, .. } => {
            for target in targets {
                for nested in &target.effects {
                    collect_spell_damage_bonus_markers(nested, markers);
                }
            }
        }
        _ => {}
    }
}

pub(in crate::engine) fn apply_healing_spell_effect(
    state: &mut GameState,
    ruleset_catalog: &RulesetCatalog,
    target: CombatTarget,
    effect: &SpellEffect,
    application: &SpellEffectApplication,
    effective_spell_level: u8,
) -> Result<(), String> {
    let SpellEffectApplication::Healing {
        target: actual_target,
        roll,
        previous_hit_points,
        current_hit_points,
    } = application
    else {
        return Err("spell healing application does not match its typed effect".to_owned());
    };
    if target != *actual_target {
        return Err("spell healing application targets a different combatant".to_owned());
    }
    let (dice, modifier, target_hp_at_most_percent) = match effect {
        SpellEffect::Healing { dice } => (dice, 0, None),
        SpellEffect::CastingAbilityHealing {
            dice,
            ability_modifier_multiplier,
            target_hp_at_most_percent,
            ..
        } => {
            let modifier = healing_ability_modifier(state, ruleset_catalog)?
                .checked_mul(i16::from(*ability_modifier_multiplier))
                .ok_or_else(|| "spell healing modifier exceeds the supported range".to_owned())?;
            (dice, modifier, *target_hp_at_most_percent)
        }
        _ => return Err("spell healing application does not match its typed effect".to_owned()),
    };
    let feature_bonus = spell_healing_feature_bonus(state, ruleset_catalog, effective_spell_level)?;
    let modifier = modifier
        .checked_add(feature_bonus)
        .ok_or_else(|| "spell healing modifier exceeds the supported range".to_owned())?;
    validate_effect_roll(roll, dice, modifier)?;
    let (current, maximum) = target_hit_points(state, ruleset_catalog, target)?;
    validate_target_hp_threshold(current, maximum, target_hp_at_most_percent)?;
    let expected = current
        .saturating_add(i32::from(roll.total.max(0)))
        .min(maximum);
    if current != *previous_hit_points || expected != *current_hit_points {
        return Err("spell healing snapshot does not match the current target".to_owned());
    }
    set_target_hit_points(state, target, *current_hit_points)
}
