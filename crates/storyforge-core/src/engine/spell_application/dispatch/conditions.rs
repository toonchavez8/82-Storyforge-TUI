//! Validate conditions spell application snapshots.

use super::super::super::{
    CombatOutcome, CombatTarget, GameState, RulesetCatalog, SpellCastSource,
    SpellDamageApplication, SpellEffect, SpellEffectApplication, WorldConditionSpellChange,
    apply_condition_cure_spell_effect, apply_condition_spell_effect,
    apply_world_condition_spell_effect, condition_can_be_untracked_outside_duel,
    condition_duration_for_target, exhaustion_effects_for_target,
    expected_temporary_exhaustion_state, next_exhaustion_level, set_player_hit_points,
    set_target_hit_points, target_hit_points, temporary_exhaustion_levels,
};

#[expect(
    clippy::too_many_lines,
    reason = "condition snapshots preserve duration, source, and save timing"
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
            SpellEffect::ConditionalConditionByTargetHitPoints { .. },
            SpellEffectApplication::ConditionalConditionByTargetHitPoints { .. },
        ) => super::hit_point_conditions::apply(
            state,
            ruleset_catalog,
            target,
            effect,
            application,
            damage_application,
            cast_source,
        )?,
        (
            SpellEffect::ConditionalByTargetHitPoints { .. },
            SpellEffectApplication::ConditionalByTargetHitPoints { .. },
        )
        | (SpellEffect::KillTarget, SpellEffectApplication::TargetKilled { .. }) => {
            super::hit_point_effects::apply(
                state,
                ruleset_catalog,
                target,
                effect,
                application,
                damage_application,
                cast_source,
            )?;
        }
        (
            SpellEffect::ApplyCondition {
                condition,
                rounds,
                save_timing,
                target_duration_overrides,
                ..
            },
            SpellEffectApplication::WorldConditionsChanged {
                target: actual_target,
                condition: actual_condition,
                source_spell,
                source_spell_level,
                previous,
                current,
            },
        ) if target == *actual_target && condition == actual_condition => {
            let duration = condition_duration_for_target(
                state,
                ruleset_catalog,
                condition,
                target,
                *rounds,
                target_duration_overrides,
            )?;
            apply_world_condition_spell_effect(
                state,
                ruleset_catalog,
                WorldConditionSpellChange {
                    target,
                    condition,
                    rounds: Some(duration.rounds),
                    save_timing: *save_timing,
                    replace_existing_duration: duration.replace_existing,
                    cast_source,
                    source_spell: source_spell.as_ref(),
                    source_spell_level: *source_spell_level,
                    previous,
                    current,
                },
            )?;
        }
        (
            SpellEffect::RemoveCondition { condition },
            SpellEffectApplication::WorldConditionsChanged {
                target: actual_target,
                condition: actual_condition,
                source_spell,
                source_spell_level,
                previous,
                current,
            },
        ) if target == *actual_target && condition == actual_condition => {
            apply_world_condition_spell_effect(
                state,
                ruleset_catalog,
                WorldConditionSpellChange {
                    target,
                    condition,
                    rounds: None,
                    save_timing: crate::ConditionSaveTiming::EndOfTurn,
                    replace_existing_duration: false,
                    cast_source,
                    source_spell: source_spell.as_ref(),
                    source_spell_level: *source_spell_level,
                    previous,
                    current,
                },
            )?;
        }
        (
            SpellEffect::ApplyCondition {
                condition,
                rounds,
                ends_on_save,
                save_timing,
                damage_at_target_turn_end,
                target_duration_overrides,
            },
            SpellEffectApplication::ConditionsChanged {
                target: actual_target,
                condition: actual_condition,
                source_spell,
                source_spell_level,
                previous,
                current,
                temporary_exhaustion,
            },
        ) if target == *actual_target
            && condition == actual_condition
            && temporary_exhaustion.is_none() =>
        {
            let delayed_damage =
                damage_application.delayed_damage(damage_at_target_turn_end.as_ref());
            let rounds = condition_duration_for_target(
                state,
                ruleset_catalog,
                condition,
                target,
                *rounds,
                target_duration_overrides,
            )?;
            let duration = rounds;
            apply_condition_spell_effect(
                state,
                ruleset_catalog,
                target,
                condition,
                Some(duration.rounds),
                ends_on_save.as_ref(),
                *save_timing,
                delayed_damage,
                damage_application.half_damage,
                duration.replace_existing,
                cast_source,
                source_spell.as_ref(),
                *source_spell_level,
                previous,
                current,
                None,
                None,
            )?;
        }
        (
            SpellEffect::ApplyTemporaryExhaustionCondition {
                condition,
                rounds,
                ends_on_save,
                save_timing,
                levels,
                upcast,
            },
            SpellEffectApplication::ConditionsChanged {
                target: actual_target,
                condition: actual_condition,
                source_spell,
                source_spell_level,
                previous,
                current,
                temporary_exhaustion: Some(temporary_exhaustion),
            },
        ) if target == *actual_target && condition == actual_condition => {
            let requested_levels = temporary_exhaustion_levels(*levels, upcast, cast_spell_level);
            let combat = state
                .combat
                .as_ref()
                .ok_or_else(|| "temporary exhaustion requires an active duel".to_owned())?;
            let expected =
                expected_temporary_exhaustion_state(combat, condition, requested_levels)?;
            if expected != *temporary_exhaustion {
                return Err(
                    "temporary exhaustion snapshot does not match the current duel".to_owned(),
                );
            }
            apply_condition_spell_effect(
                state,
                ruleset_catalog,
                target,
                condition,
                Some(*rounds),
                Some(ends_on_save),
                *save_timing,
                None,
                false,
                false,
                cast_source,
                source_spell.as_ref(),
                *source_spell_level,
                previous,
                current,
                Some(temporary_exhaustion),
                Some(requested_levels),
            )?;
        }
        (
            effect @ SpellEffect::ApplyCondition { condition, .. },
            SpellEffectApplication::ConditionNotTrackedOutsideDuel {
                target: actual_target,
                condition: actual_condition,
            },
        ) if target == CombatTarget::Player
            && target == *actual_target
            && condition == actual_condition
            && state.combat.is_none()
            && condition_can_be_untracked_outside_duel(effect, ruleset_catalog) => {}
        (
            SpellEffect::RemoveCondition { condition },
            SpellEffectApplication::ConditionsChanged {
                target: actual_target,
                condition: actual_condition,
                source_spell,
                source_spell_level,
                previous,
                current,
                ..
            },
        ) if target == *actual_target && condition == actual_condition => {
            apply_condition_spell_effect(
                state,
                ruleset_catalog,
                target,
                condition,
                None,
                None,
                crate::ConditionSaveTiming::EndOfTurn,
                None,
                false,
                false,
                cast_source,
                source_spell.as_ref(),
                *source_spell_level,
                previous,
                current,
                None,
                None,
            )?;
        }
        (
            SpellEffect::AddExhaustion { levels, maximum },
            SpellEffectApplication::ExhaustionChanged {
                target: actual_target,
                previous_levels,
                current_levels,
                maximum: actual_maximum,
            },
        ) if target == *actual_target
            && maximum == actual_maximum
            && ruleset_catalog
                .exhaustion
                .as_ref()
                .is_none_or(|profile| *maximum <= profile.maximum_level) =>
        {
            let previous = match target {
                CombatTarget::Player => {
                    state
                        .character
                        .as_ref()
                        .ok_or_else(|| {
                            "a persistent character is required for player exhaustion".to_owned()
                        })?
                        .exhaustion_levels
                }
                CombatTarget::Enemy => state
                    .combat
                    .as_ref()
                    .map(|combat| combat.enemy_exhaustion_levels)
                    .ok_or_else(|| "opponent exhaustion requires an active duel".to_owned())?,
                CombatTarget::AdditionalOpponent(_) => {
                    return Err("additional opponents do not yet track exhaustion".to_owned());
                }
                CombatTarget::Ally(_) => {
                    return Err("encounter allies do not yet track exhaustion".to_owned());
                }
            };
            let expected = next_exhaustion_level(previous, *levels, *maximum)?;
            if previous != *previous_levels || expected != *current_levels {
                return Err("exhaustion snapshot does not match the current target".to_owned());
            }
            match target {
                CombatTarget::Player => {
                    let character = state.character.as_mut().ok_or_else(|| {
                        "a persistent character is required for player exhaustion".to_owned()
                    })?;
                    character.exhaustion_levels = *current_levels;
                }
                CombatTarget::Enemy => {
                    let combat = state
                        .combat
                        .as_mut()
                        .ok_or_else(|| "opponent exhaustion requires an active duel".to_owned())?;
                    combat.enemy_exhaustion_levels = *current_levels;
                }
                CombatTarget::AdditionalOpponent(_) => {
                    return Err("additional opponents do not yet track exhaustion".to_owned());
                }
                CombatTarget::Ally(_) => {
                    return Err("encounter allies do not yet track exhaustion".to_owned());
                }
            }
            let effects = exhaustion_effects_for_target(state, ruleset_catalog, target);
            if effects.dead {
                match target {
                    CombatTarget::Player => {
                        set_player_hit_points(state, 0);
                        if let Some(combat) = state.combat.as_mut() {
                            combat.outcome = Some(CombatOutcome::Defeat);
                        }
                    }
                    CombatTarget::Enemy => {
                        if let Some(combat) = state.combat.as_mut() {
                            combat.enemy_hp = 0;
                            combat.outcome = Some(CombatOutcome::Victory);
                        }
                    }
                    CombatTarget::AdditionalOpponent(_) | CombatTarget::Ally(_) => {
                        return Err("additional opponents do not yet track exhaustion".to_owned());
                    }
                }
            } else if effects.maximum_hit_points_halved
                && let Ok((hit_points, maximum)) = target_hit_points(state, ruleset_catalog, target)
                && hit_points > maximum
            {
                let _ = set_target_hit_points(state, target, maximum);
            }
        }
        (
            SpellEffect::RemoveOneCondition { conditions, .. },
            SpellEffectApplication::ConditionCureResolved {
                target: actual_target,
                condition,
                previous,
                current,
            },
        ) if target == *actual_target
            && condition
                .as_ref()
                .is_none_or(|condition| conditions.contains(condition)) =>
        {
            apply_condition_cure_spell_effect(
                state,
                target,
                condition.as_ref(),
                previous.as_deref(),
                current.as_deref(),
            )?;
        }
        _ => return Err("spell effect application does not match its typed effect".to_owned()),
    }
    Ok(())
}
