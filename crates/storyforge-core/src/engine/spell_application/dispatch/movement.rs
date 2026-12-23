//! Validate movement spell application snapshots.

use super::super::super::{
    CombatTarget, GameState, KnockbackParameters, RulesetCatalog, SpellCastSource,
    SpellDamageApplication, SpellEffect, SpellEffectApplication,
    apply_contested_knockback_spell_effect, apply_held_object_disarm_protection,
    apply_held_object_drop, apply_held_object_knockback, apply_knockback_spell_effect,
    apply_pull_together_spell_effect,
};

#[expect(
    clippy::too_many_lines,
    reason = "movement snapshots validate positions and held objects"
)]
pub(super) fn apply(
    state: &mut GameState,
    ruleset_catalog: &RulesetCatalog,
    target: CombatTarget,
    effect: &SpellEffect,
    application: &SpellEffectApplication,
    _damage_application: SpellDamageApplication,
    cast_source: SpellCastSource<'_>,
) -> Result<(), String> {
    let cast_spell_level = cast_source.level;
    match (effect, application) {
        (
            SpellEffect::Knockback {
                base_feet,
                casting_modifier_multiplier,
                feet_per_spell_level_above_base,
                allow_held_object_target: true,
                contest_strength_modifier: Some(caster_modifier),
            },
            SpellEffectApplication::HeldObjectKnockbackResolved {
                target: actual_target,
                object,
                caster_check,
                holder_check,
                success,
                distance_feet,
                previous_held_objects,
                current_held_objects,
                previous_dropped_objects,
                current_dropped_objects,
            },
        ) if target == CombatTarget::Enemy && target == *actual_target => {
            apply_held_object_knockback(
                state,
                ruleset_catalog,
                cast_source,
                KnockbackParameters {
                    base_feet: *base_feet,
                    casting_modifier_multiplier: *casting_modifier_multiplier,
                    feet_per_spell_level_above_base: *feet_per_spell_level_above_base,
                },
                *caster_modifier,
                object,
                caster_check,
                holder_check,
                *success,
                *distance_feet,
                previous_held_objects,
                current_held_objects,
                previous_dropped_objects,
                current_dropped_objects,
            )?;
        }
        (
            SpellEffect::Knockback {
                base_feet,
                casting_modifier_multiplier,
                feet_per_spell_level_above_base,
                contest_strength_modifier: Some(caster_modifier),
                ..
            },
            SpellEffectApplication::ContestedKnockbackResolved {
                target: actual_target,
                caster_check,
                target_check,
                success,
                pushed_feet,
                previous_distance_feet,
                current_distance_feet,
            },
        ) if target == CombatTarget::Enemy && target == *actual_target => {
            apply_contested_knockback_spell_effect(
                state,
                ruleset_catalog,
                cast_source,
                KnockbackParameters {
                    base_feet: *base_feet,
                    casting_modifier_multiplier: *casting_modifier_multiplier,
                    feet_per_spell_level_above_base: *feet_per_spell_level_above_base,
                },
                *caster_modifier,
                caster_check,
                target_check,
                *success,
                (
                    *pushed_feet,
                    *previous_distance_feet,
                    *current_distance_feet,
                ),
            )?;
        }
        (
            SpellEffect::Knockback {
                base_feet,
                casting_modifier_multiplier,
                feet_per_spell_level_above_base,
                ..
            },
            SpellEffectApplication::KnockbackResolved {
                target: actual_target,
                pushed_feet,
                previous_distance_feet,
                current_distance_feet,
            },
        ) if target == *actual_target => {
            apply_knockback_spell_effect(
                state,
                ruleset_catalog,
                cast_source,
                KnockbackParameters {
                    base_feet: *base_feet,
                    casting_modifier_multiplier: *casting_modifier_multiplier,
                    feet_per_spell_level_above_base: *feet_per_spell_level_above_base,
                },
                (
                    *pushed_feet,
                    *previous_distance_feet,
                    *current_distance_feet,
                ),
            )?;
        }
        (
            SpellEffect::PullTogether {
                base_feet_per_actor,
                feet_per_slot_above_base,
                mode,
            },
            SpellEffectApplication::PullResolved {
                target: actual_target,
                pulled_feet,
                previous_distance_feet,
                current_distance_feet,
            },
        ) if target == CombatTarget::Enemy && target == *actual_target => {
            apply_pull_together_spell_effect(
                state,
                ruleset_catalog,
                cast_source,
                *base_feet_per_actor,
                *feet_per_slot_above_base,
                *mode,
                (
                    *pulled_feet,
                    *previous_distance_feet,
                    *current_distance_feet,
                ),
            )?;
        }
        (
            SpellEffect::DropHeldObject {
                base_distance_feet,
                distance_feet_per_slot_above_base,
            },
            SpellEffectApplication::HeldObjectDropped {
                target: actual_target,
                object,
                distance_feet,
                direction,
                previous_held_objects,
                current_held_objects,
                previous_dropped_objects,
                current_dropped_objects,
            },
        ) if target == CombatTarget::Enemy && target == *actual_target => {
            apply_held_object_drop(
                state,
                ruleset_catalog,
                cast_source.slot_level.unwrap_or(cast_spell_level),
                *base_distance_feet,
                *distance_feet_per_slot_above_base,
                cast_source.spell,
                object,
                *distance_feet,
                *direction,
                previous_held_objects,
                current_held_objects,
                previous_dropped_objects,
                current_dropped_objects,
            )?;
        }
        (
            SpellEffect::ProtectHeldObjectAgainstDisarm { rounds },
            SpellEffectApplication::HeldObjectDisarmProtectionApplied {
                target: actual_target,
                object_id,
                rounds: actual_rounds,
                expires_after_round,
                previous_held_objects,
                current_held_objects,
            },
        ) if target == CombatTarget::Enemy
            && target == *actual_target
            && cast_source.use_player_casting_features =>
        {
            apply_held_object_disarm_protection(
                state,
                object_id,
                *rounds,
                *actual_rounds,
                *expires_after_round,
                previous_held_objects,
                current_held_objects,
            )?;
        }
        (
            SpellEffect::DropHeldObject { .. },
            SpellEffectApplication::HeldObjectDropHadNoTargetObject {
                target: actual_target,
            },
        ) if target == CombatTarget::Enemy && target == *actual_target => {
            let combat = state
                .combat
                .as_ref()
                .ok_or_else(|| "dropping an opponent's held object requires a duel".to_owned())?;
            if target != CombatTarget::Enemy || !combat.enemy_held_objects.is_empty() {
                return Err("no-object drop snapshot does not match the opponent".to_owned());
            }
        }
        _ => return Err("spell effect application does not match its typed effect".to_owned()),
    }
    Ok(())
}
