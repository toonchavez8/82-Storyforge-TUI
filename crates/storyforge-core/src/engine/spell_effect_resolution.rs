//! Resolve spell effects against the current state.

use super::{
    ChaCha8Rng, DiceRoll, GameState, SpellDamageApplication, SpellDamageParameters, SpellEffect,
    SpellEffectApplication, SpellEffectResolutionContext, condition_duration_for_target,
    resolve_all_spell_dispels, resolve_casting_ability_healing,
    resolve_combat_area_tag_dispel_effect, resolve_condition_cure_spell_effect,
    resolve_condition_spell_effect, resolve_dispel_spell_effect, resolve_exhaustion_spell_effect,
    resolve_held_object_disarm_protection, resolve_held_object_drop,
    resolve_hostile_spell_interruption, resolve_knockback_spell_effect,
    resolve_pull_together_spell_effect, resolve_resource_spell_effect,
    resolve_scene_flag_spell_effect, resolve_spell_damage, resolve_spell_healing,
    resolve_tagged_spell_dispel_effect, resolve_temporary_exhaustion_condition,
    spell_healing_feature_bonus, spellcasting_ability_modifier_for_resolution,
    take_spell_damage_bonus_dice, target_hit_points, validate_stabilize_target,
};

pub(super) fn resolve_spell_effect_application(
    state: &GameState,
    context: &SpellEffectResolutionContext<'_>,
    effect: &SpellEffect,
    half_damage: bool,
    rng: &mut ChaCha8Rng,
) -> Result<(SpellEffectApplication, Option<DiceRoll>), String> {
    resolve_spell_effect_application_with_damage_override(
        state,
        context,
        effect,
        SpellDamageApplication {
            half_damage,
            damage_multiplier_override: None,
        },
        rng,
    )
}

#[expect(
    clippy::too_many_lines,
    reason = "the resolver exhaustively dispatches each typed spell effect to its dedicated handler"
)]
pub(super) fn resolve_spell_effect_application_with_damage_override(
    state: &GameState,
    context: &SpellEffectResolutionContext<'_>,
    effect: &SpellEffect,
    damage_application: SpellDamageApplication,
    rng: &mut ChaCha8Rng,
) -> Result<(SpellEffectApplication, Option<DiceRoll>), String> {
    match effect {
        SpellEffect::RangedSpellAttack { .. }
        | SpellEffect::SavingThrow { .. }
        | SpellEffect::Area { .. }
        | SpellEffect::CreateCombatArea { .. }
        | SpellEffect::HitPointBudgetAreaCondition { .. }
        | SpellEffect::ApplyConditionOnSaveFailureBy { .. } => {
            Err("attack and saving-throw effects require their targeted resolver".to_owned())
        }
        SpellEffect::DropHeldObject {
            base_distance_feet,
            distance_feet_per_slot_above_base,
        } => resolve_held_object_drop(
            state,
            context,
            *base_distance_feet,
            *distance_feet_per_slot_above_base,
            rng,
        ),
        SpellEffect::ProtectHeldObjectAgainstDisarm { rounds } => {
            resolve_held_object_disarm_protection(state, context, *rounds)
        }
        SpellEffect::InterruptHostileSpell {
            ability_check_dc_base,
            condition,
            rounds,
        } => resolve_hostile_spell_interruption(
            state,
            context,
            *ability_check_dc_base,
            condition,
            *rounds,
            rng,
        ),
        SpellEffect::Damage {
            dice,
            damage_type,
            double_damage_to_magic_resistance,
        } => resolve_spell_damage(
            state,
            context,
            &SpellDamageParameters {
                dice,
                bonus_dice: take_spell_damage_bonus_dice(context),
                damage_type,
                double_damage_to_magic_resistance: *double_damage_to_magic_resistance,
                modifier: 0,
                half_damage: damage_application.half_damage,
                damage_multiplier_override: damage_application.damage_multiplier_override,
            },
            rng,
        ),
        SpellEffect::CastingAbilityDamage {
            dice,
            damage_type,
            ability_modifier_multiplier,
            double_damage_to_magic_resistance,
        } => {
            let modifier = spellcasting_ability_modifier_for_resolution(state, context)?
                .checked_mul(i16::from(*ability_modifier_multiplier))
                .ok_or_else(|| "spell damage modifier exceeds the supported range".to_owned())?;
            resolve_spell_damage(
                state,
                context,
                &SpellDamageParameters {
                    dice,
                    bonus_dice: take_spell_damage_bonus_dice(context),
                    damage_type,
                    double_damage_to_magic_resistance: *double_damage_to_magic_resistance,
                    modifier,
                    half_damage: damage_application.half_damage,
                    damage_multiplier_override: damage_application.damage_multiplier_override,
                },
                rng,
            )
        }
        SpellEffect::Healing { dice } => {
            let bonus = spell_healing_feature_bonus(
                state,
                context.ruleset_catalog,
                context.resolution.effective_spell_level(),
            )?;
            resolve_spell_healing(state, context, dice, bonus, rng)
        }
        SpellEffect::Stabilize => {
            validate_stabilize_target(state, context.ruleset_catalog, context.target)?;
            Ok((
                SpellEffectApplication::Stabilized {
                    target: context.target,
                },
                None,
            ))
        }
        SpellEffect::CastingAbilityHealing {
            dice,
            ability_modifier_multiplier,
            target_hp_at_most_percent,
            ..
        } => resolve_casting_ability_healing(
            state,
            context,
            dice,
            *ability_modifier_multiplier,
            *target_hp_at_most_percent,
            rng,
        ),
        SpellEffect::ApplyCondition {
            condition,
            rounds,
            ends_on_save,
            save_timing,
            damage_at_target_turn_end,
            target_duration_overrides,
        } => {
            let delayed_damage =
                damage_application.delayed_damage(damage_at_target_turn_end.as_ref());
            let duration = condition_duration_for_target(
                state,
                context.ruleset_catalog,
                condition,
                context.target,
                *rounds,
                target_duration_overrides,
            )?;
            resolve_condition_spell_effect(
                state,
                context,
                condition,
                Some(duration.rounds),
                ends_on_save.as_ref(),
                *save_timing,
                delayed_damage,
                damage_application.half_damage,
                duration.replace_existing,
            )
        }
        SpellEffect::ConditionalConditionByTargetHitPoints {
            target_hit_points_at_most,
            at_or_below,
            above,
        } => {
            let (hit_points, _) =
                target_hit_points(state, context.ruleset_catalog, context.target)?;
            let selected_at_or_below = hit_points <= i32::from(*target_hit_points_at_most);
            let selected_effect = if selected_at_or_below {
                at_or_below.as_ref()
            } else {
                above.as_ref()
            };
            let (application, roll) = resolve_spell_effect_application_with_damage_override(
                state,
                context,
                selected_effect,
                damage_application,
                rng,
            )?;
            Ok((
                SpellEffectApplication::ConditionalConditionByTargetHitPoints {
                    target: context.target,
                    target_hit_points: hit_points,
                    threshold: *target_hit_points_at_most,
                    at_or_below: selected_at_or_below,
                    application: Box::new(application),
                },
                roll,
            ))
        }
        SpellEffect::ConditionalByTargetHitPoints {
            target_hit_points_at_most,
            at_or_below,
            above,
        } => {
            let (hit_points, _) =
                target_hit_points(state, context.ruleset_catalog, context.target)?;
            let selected_at_or_below = hit_points <= i32::from(*target_hit_points_at_most);
            let selected_effect = if selected_at_or_below {
                at_or_below.as_ref()
            } else {
                above.as_ref()
            };
            let (application, roll) = resolve_spell_effect_application_with_damage_override(
                state,
                context,
                selected_effect,
                damage_application,
                rng,
            )?;
            Ok((
                SpellEffectApplication::ConditionalByTargetHitPoints {
                    target: context.target,
                    target_hit_points: hit_points,
                    threshold: *target_hit_points_at_most,
                    at_or_below: selected_at_or_below,
                    application: Box::new(application),
                },
                roll,
            ))
        }
        SpellEffect::KillTarget => {
            if context.target != crate::CombatTarget::Enemy {
                return Err(
                    "instant-death effects currently require the primary duel opponent".to_owned(),
                );
            }
            let (hit_points, _) =
                target_hit_points(state, context.ruleset_catalog, context.target)?;
            Ok((
                SpellEffectApplication::TargetKilled {
                    target: context.target,
                    previous_hit_points: hit_points,
                },
                None,
            ))
        }
        SpellEffect::ApplyTemporaryExhaustionCondition {
            condition,
            rounds,
            ends_on_save,
            save_timing,
            levels,
            upcast,
        } => resolve_temporary_exhaustion_condition(
            state,
            context,
            condition,
            *rounds,
            ends_on_save,
            *save_timing,
            *levels,
            upcast,
        ),
        SpellEffect::RemoveCondition { condition } => resolve_condition_spell_effect(
            state,
            context,
            condition,
            None,
            None,
            crate::ConditionSaveTiming::EndOfTurn,
            None,
            false,
            false,
        ),
        SpellEffect::RemoveOneCondition {
            conditions,
            must_meet_source_spell_level,
        } => resolve_condition_cure_spell_effect(
            state,
            context,
            conditions,
            *must_meet_source_spell_level,
        ),
        SpellEffect::DispelSpell {
            automatic_spell_level,
            excludes_transfiguration,
            required_school,
            automatic_success_feature,
        } => resolve_dispel_spell_effect(
            state,
            context,
            *automatic_spell_level,
            *excludes_transfiguration,
            required_school.as_deref(),
            automatic_success_feature.as_ref(),
            rng,
        ),
        SpellEffect::DispelAllSpells => resolve_all_spell_dispels(state, context, rng),
        SpellEffect::DispelSpellsByConditionTag { tag } => {
            resolve_tagged_spell_dispel_effect(state, context, *tag)
        }
        SpellEffect::DispelCombatAreasBySpellTag { tag } => {
            resolve_combat_area_tag_dispel_effect(state, context, *tag)
        }
        SpellEffect::Knockback {
            base_feet,
            casting_modifier_multiplier,
            feet_per_spell_level_above_base,
            allow_held_object_target,
            contest_strength_modifier,
        } => resolve_knockback_spell_effect(
            state,
            context,
            *base_feet,
            *casting_modifier_multiplier,
            *feet_per_spell_level_above_base,
            *allow_held_object_target,
            *contest_strength_modifier,
            rng,
        ),
        SpellEffect::PullTogether {
            base_feet_per_actor,
            feet_per_slot_above_base,
            mode,
        } => resolve_pull_together_spell_effect(
            state,
            context,
            *base_feet_per_actor,
            *feet_per_slot_above_base,
            *mode,
        ),
        SpellEffect::RestoreResource { resource, amount } => {
            resolve_resource_spell_effect(state, context.target, resource, *amount)
        }
        SpellEffect::AddExhaustion { levels, maximum } => resolve_exhaustion_spell_effect(
            state,
            context.ruleset_catalog,
            context.target,
            *levels,
            *maximum,
        ),
        SpellEffect::SceneFlag { key, value, add } => {
            resolve_scene_flag_spell_effect(state, key, *value, *add)
        }
        SpellEffect::PointWandNorth | SpellEffect::PriorIncantato => {
            Err(crate::MagicError::UnsupportedEffectContext.to_string())
        }
    }
}
