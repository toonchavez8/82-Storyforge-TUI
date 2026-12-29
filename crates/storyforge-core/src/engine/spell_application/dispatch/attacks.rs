//! Validate attacks spell application snapshots.

use super::super::super::{
    CombatTarget, GameState, RulesetCatalog, SpellCastSource, SpellDamageApplication, SpellEffect,
    SpellEffectApplication, active_spell_attack_ward, apply_damage_spell_effect, attack_hits,
    combat_attack_roll_mode, ranged_spell_target_armor_class, spell_attack_modifier_for_cast,
    spell_attack_on_hit_effects, spend_next_attack_conditions_at_target, validate_attack_roll,
};
use super::apply_spell_effect_application;

#[expect(
    clippy::too_many_lines,
    reason = "attack snapshots include wards, hit rolls, and on-hit effects"
)]
pub(super) fn apply(
    state: &mut GameState,
    ruleset_catalog: &RulesetCatalog,
    target: CombatTarget,
    effect: &SpellEffect,
    application: &SpellEffectApplication,
    damage_application: SpellDamageApplication,
    cast_source: SpellCastSource<'_>,
) -> Result<(), String> {
    let cast_spell_level = cast_source.level;
    match (effect, application) {
        (
            SpellEffect::RangedSpellAttack { .. },
            SpellEffectApplication::SpellAttackWardPrevented {
                target: warded_target,
                condition,
                spell_level,
                proficiency_bonus,
            },
        ) => {
            if cast_source.use_player_casting_features || target != CombatTarget::Player {
                return Err("spell-attack ward cannot stop this caster or target".to_owned());
            }
            let expected =
                active_spell_attack_ward(state, ruleset_catalog, target, cast_spell_level)?;
            if expected.as_ref() != Some(&(condition.clone(), *proficiency_bonus))
                || *warded_target != target
                || *spell_level != cast_spell_level
            {
                return Err("spell-attack ward snapshot does not match the active ward".to_owned());
            }
        }
        (
            SpellEffect::RangedSpellAttack {
                on_hit,
                on_miss,
                half_damage_on_miss,
                ..
            },
            SpellEffectApplication::RangedSpellAttack {
                roll,
                target_ac,
                hit,
                on_hit: applications,
                on_miss: miss_applications,
            },
        ) => {
            let attacker = if cast_source.spell_attack_bonus_override.is_some() {
                CombatTarget::Enemy
            } else {
                CombatTarget::Player
            };
            let modifier = spell_attack_modifier_for_cast(
                state,
                ruleset_catalog,
                cast_source.spell_attack_bonus_override,
                attacker,
            )?;
            let mode = combat_attack_roll_mode(
                state,
                state.combat.as_ref(),
                attacker,
                target,
                ruleset_catalog,
            );
            let mode = if cast_source.foresight_roll_used
                && roll.request.mode == crate::RollMode::Normal
            {
                crate::RollMode::Normal
            } else {
                mode
            };
            validate_attack_roll(roll, modifier, mode)?;
            let expected_ac = ranged_spell_target_armor_class(
                state,
                ruleset_catalog,
                target,
                cast_source.use_player_casting_features,
            )?;
            let expected_hit = attack_hits(roll, expected_ac);
            if *target_ac != expected_ac || *hit != expected_hit {
                return Err("spell attack snapshot does not match the current target".to_owned());
            }
            spend_next_attack_conditions_at_target(state, ruleset_catalog, attacker, target);
            if expected_hit {
                if !miss_applications.is_empty() {
                    return Err("a hit spell attack cannot apply on-miss effects".to_owned());
                }
                let on_hit_effects = spell_attack_on_hit_effects(on_hit, roll);
                if on_hit_effects.len() != applications.len() {
                    return Err("spell attack is missing its on-hit effect snapshots".to_owned());
                }
                for (effect, application) in on_hit_effects.iter().zip(applications) {
                    apply_spell_effect_application(
                        state,
                        ruleset_catalog,
                        target,
                        effect,
                        application,
                        false,
                        cast_source,
                    )?;
                }
            } else {
                if !applications.is_empty() {
                    return Err("a missed spell attack cannot apply on-hit effects".to_owned());
                }
                if on_miss.len() != miss_applications.len() {
                    return Err("spell attack is missing its on-miss effect snapshots".to_owned());
                }
                for (effect, application) in on_miss.iter().zip(miss_applications) {
                    apply_spell_effect_application(
                        state,
                        ruleset_catalog,
                        target,
                        effect,
                        application,
                        *half_damage_on_miss,
                        cast_source,
                    )?;
                }
            }
        }
        (
            SpellEffect::Damage { .. } | SpellEffect::CastingAbilityDamage { .. },
            SpellEffectApplication::Damage {
                half_damage: actual_half_damage,
                ..
            },
        ) if damage_application.half_damage == *actual_half_damage => {
            apply_damage_spell_effect(
                state,
                ruleset_catalog,
                target,
                effect,
                application,
                damage_application,
                cast_source,
            )?;
        }
        _ => return Err("spell effect application does not match its typed effect".to_owned()),
    }
    Ok(())
}
