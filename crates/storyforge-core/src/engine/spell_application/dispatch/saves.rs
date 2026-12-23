//! Validate saves spell application snapshots.

use super::super::super::{
    CombatTarget, GameState, RulesetCatalog, SpellCastSource, SpellDamageApplication, SpellEffect,
    SpellEffectApplication, combat_conditions, consume_saving_throw_penalty, save_failure_margin,
    saving_throw_damage_outcome, spell_save_dc_for_resolution, spell_saving_throw_state,
    validate_attack_roll, validate_saving_throw_penalty_roll,
};
use super::apply_spell_effect_application_with_damage_override;

#[expect(
    clippy::too_many_lines,
    reason = "saving throws validate roll modes, damage, and nested effects together"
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
    match (effect, application) {
        (
            SpellEffect::SavingThrow {
                ability,
                on_success,
                on_failure,
                half_damage_on_success,
                ..
            },
            SpellEffectApplication::SavingThrow {
                roll,
                dc,
                auto_failed,
                roll_mode,
                penalty_condition: penalty_condition_snapshot,
                penalty_roll,
                success,
                effects,
            },
        ) => {
            let (base_modifier, expected_auto_failed) = spell_saving_throw_state(
                state,
                ruleset_catalog,
                target,
                ability,
                cast_source.use_player_casting_features,
            )?;
            let (penalty_condition, penalty_total) = validate_saving_throw_penalty_roll(
                combat_conditions(state),
                ruleset_catalog,
                target,
                penalty_roll.as_deref(),
            )?;
            if penalty_condition.as_ref() != penalty_condition_snapshot.as_ref() {
                return Err(
                    "saving throw penalty condition does not match the active condition".to_owned(),
                );
            }
            let modifier = base_modifier
                .checked_sub(penalty_total)
                .ok_or_else(|| "saving throw penalty exceeds the supported modifier".to_owned())?;
            validate_attack_roll(roll, modifier, *roll_mode)?;
            let expected_dc =
                spell_save_dc_for_resolution(state, ruleset_catalog, cast_source.save_dc_override)?;
            let expected_success = !expected_auto_failed && roll.total >= i16::from(expected_dc);
            if *dc != expected_dc
                || *auto_failed != expected_auto_failed
                || *success != expected_success
            {
                return Err("saving throw snapshot does not match the current target".to_owned());
            }
            let branch = if expected_success {
                on_success
            } else {
                on_failure
            };
            if branch.len() != effects.len() {
                return Err("saving throw is missing its outcome effect snapshots".to_owned());
            }
            if let Some(condition) = penalty_condition {
                consume_saving_throw_penalty(state, target, &condition);
            }
            let damage_outcome = saving_throw_damage_outcome(
                state,
                ruleset_catalog,
                target,
                ability,
                expected_success,
                *half_damage_on_success,
            );
            let save_damage = SpellDamageApplication {
                half_damage: damage_outcome == crate::SaveDamageOutcome::Half,
                damage_multiplier_override: (damage_outcome == crate::SaveDamageOutcome::Prevented)
                    .then_some(0),
            };
            for (effect, application) in branch.iter().zip(effects) {
                let effect_damage = save_damage.for_effect(effect);
                if let SpellEffect::ApplyConditionOnSaveFailureBy {
                    minimum_failure_by,
                    effect: inner_effect,
                } = effect
                {
                    let margin = save_failure_margin(roll.total, expected_dc);
                    let SpellEffect::ApplyCondition {
                        condition: expected_condition,
                        ..
                    } = inner_effect.as_ref()
                    else {
                        return Err("save-margin effects must wrap a condition effect".to_owned());
                    };
                    if margin < i16::from(*minimum_failure_by) {
                        if !matches!(
                            application,
                            SpellEffectApplication::ConditionSkippedBySaveMargin {
                                target: actual_target,
                                condition,
                                failure_by,
                                minimum_failure_by: actual_minimum,
                            } if *actual_target == target
                                && condition == expected_condition
                                && *failure_by == margin
                                && actual_minimum == minimum_failure_by
                        ) {
                            return Err(
                                "save-margin condition snapshot does not match its failed save"
                                    .to_owned(),
                            );
                        }
                        continue;
                    }
                    if matches!(
                        application,
                        SpellEffectApplication::ConditionSkippedBySaveMargin { .. }
                    ) {
                        return Err(
                            "save-margin condition was skipped despite meeting its threshold"
                                .to_owned(),
                        );
                    }
                    apply_spell_effect_application_with_damage_override(
                        state,
                        ruleset_catalog,
                        target,
                        inner_effect,
                        application,
                        effect_damage,
                        cast_source,
                    )?;
                    continue;
                }
                apply_spell_effect_application_with_damage_override(
                    state,
                    ruleset_catalog,
                    target,
                    effect,
                    application,
                    effect_damage,
                    cast_source,
                )?;
            }
        }
        (
            SpellEffect::SavingThrow {
                ability,
                on_success,
                half_damage_on_success,
                ..
            },
            SpellEffectApplication::SavingThrowAutomaticallySucceeded { dc, effects },
        ) => {
            if cast_source.automatic_success_target != Some(target)
                || cast_source.save_dc_override.is_none()
            {
                return Err(
                    "automatic saving throw success is not authorized for this target".to_owned(),
                );
            }
            let expected_dc =
                spell_save_dc_for_resolution(state, ruleset_catalog, cast_source.save_dc_override)?;
            if *dc != expected_dc {
                return Err("automatic saving throw DC does not match the caster".to_owned());
            }
            if on_success.len() != effects.len() {
                return Err(
                    "automatic saving throw is missing its success effect snapshots".to_owned(),
                );
            }
            let damage_outcome = saving_throw_damage_outcome(
                state,
                ruleset_catalog,
                target,
                ability,
                true,
                *half_damage_on_success,
            );
            let save_damage = SpellDamageApplication {
                half_damage: damage_outcome == crate::SaveDamageOutcome::Half,
                damage_multiplier_override: (damage_outcome == crate::SaveDamageOutcome::Prevented)
                    .then_some(0),
            };
            for (effect, application) in on_success.iter().zip(effects) {
                if matches!(effect, SpellEffect::ApplyConditionOnSaveFailureBy { .. }) {
                    return Err(
                        "automatic saving throw success cannot apply a failed-save-only effect"
                            .to_owned(),
                    );
                }
                apply_spell_effect_application_with_damage_override(
                    state,
                    ruleset_catalog,
                    target,
                    effect,
                    application,
                    save_damage.for_effect(effect),
                    cast_source,
                )?;
            }
        }
        _ => return Err("spell effect application does not match its typed effect".to_owned()),
    }
    Ok(())
}
