//! Validate areas spell application snapshots.

use crate::SpellTargets;

use super::super::super::{
    CombatTarget, GameState, RulesetCatalog, SpellCastSource, SpellDamageApplication, SpellEffect,
    SpellEffectApplication, apply_area_push, area_affected_targets,
    area_affected_targets_for_spell, area_target_damage_rolls, is_concentration_spell,
    spell_area_radius_for_cast_with_features, target_hit_points, validate_effect_roll,
};
use super::apply_spell_effect_application;

#[expect(
    clippy::too_many_lines,
    reason = "area snapshots validate geometry and each affected target"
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
            SpellEffect::CreateCombatArea {
                kind,
                radius_feet,
                duration_rounds,
                disperses_at_wind_speed_mph,
                range_feet,
                dispel_light_up_to_spell_level,
                blocks_spell_levels_through,
                ..
            },
            SpellEffectApplication::CombatAreaCreated {
                area,
                dispelled_conditions,
            },
        ) => {
            let expected_radius = spell_area_radius_for_cast_with_features(
                state,
                ruleset_catalog,
                cast_source.spell,
                *radius_feet,
                cast_source.use_player_casting_features,
            )?;
            if area.kind != *kind
                || area.source_spell != *cast_source.spell
                || area.radius_feet != expected_radius
                || area.rounds_remaining != *duration_rounds
                || area.requires_concentration
                    != is_concentration_spell(
                        ruleset_catalog,
                        cast_source.spell,
                        cast_source.slot_level,
                    )
                || area.disperses_at_wind_speed_mph != *disperses_at_wind_speed_mph
                || area.blocks_spell_levels_through != *blocks_spell_levels_through
                || area.center_feet_from_player < 0
                || area.center_feet_from_player > i32::from(*range_feet)
            {
                return Err("persistent area snapshot does not match the spell cast".to_owned());
            }
            let combat = state
                .combat
                .as_ref()
                .filter(|combat| combat.outcome.is_none())
                .ok_or_else(|| "persistent combat areas require an active duel".to_owned())?;
            if combat.setup.opponent.is_none() {
                return Err("persistent combat areas require a modeled duel opponent".to_owned());
            }
            let expected_dispelled_conditions =
                super::super::super::spell_areas::light_conditions_removed_by_area(
                    combat,
                    ruleset_catalog,
                    area,
                    *dispel_light_up_to_spell_level,
                );
            if *dispelled_conditions != expected_dispelled_conditions {
                return Err(
                    "Darkness light-dispel snapshot does not match active light sources".to_owned(),
                );
            }
            let combat = state
                .combat
                .as_mut()
                .filter(|combat| combat.outcome.is_none())
                .ok_or_else(|| "persistent combat areas require an active duel".to_owned())?;
            combat
                .conditions
                .retain(|active| !dispelled_conditions.contains(active));
            combat.areas.push(area.clone());
        }
        (
            SpellEffect::Area {
                radius_feet: expected_radius,
                push_non_center_on_failure_feet,
                effects,
                ..
            },
            SpellEffectApplication::Area {
                center,
                center_feet_from_player,
                radius_feet,
                targets,
            },
        ) if target == *center => {
            let expected_radius = spell_area_radius_for_cast_with_features(
                state,
                ruleset_catalog,
                cast_source.spell,
                *expected_radius,
                cast_source.use_player_casting_features,
            )?;
            if *radius_feet != expected_radius {
                return Err(
                    "area spell snapshot radius does not match its active features".to_owned(),
                );
            }
            let expected_targets = area_affected_targets_for_spell(
                state,
                ruleset_catalog,
                cast_source.spell,
                *center,
                *radius_feet,
                *center_feet_from_player,
                cast_source.use_player_casting_features,
            )?;
            let base_spell_level = ruleset_catalog
                .spells
                .iter()
                .find(|spell| spell.id == *cast_source.spell)
                .map(|spell| spell.level)
                .ok_or_else(|| "the area spell is missing from its ruleset".to_owned())?;
            let expected_targets = expected_targets.into_iter().filter(|area_target| {
                !state.combat.as_ref().is_some_and(|combat| {
                    combat.barrier_blocks_effect_from(
                        cast_source.caster,
                        *area_target,
                        Some(base_spell_level),
                    )
                })
            });
            if targets
                .iter()
                .map(|area_target| area_target.target)
                .ne(expected_targets)
            {
                return Err(
                    "area spell snapshot does not match the current duel geometry".to_owned(),
                );
            }
            if let Some(shared_rolls) = targets.iter().find_map(area_target_damage_rolls)
                && targets.iter().any(|area_target| {
                    area_target_damage_rolls(area_target).is_some_and(|rolls| rolls != shared_rolls)
                })
            {
                return Err("area spell targets must share their damage rolls".to_owned());
            }
            let requires_selected_center = ruleset_catalog.spells.iter().any(|spell| {
                spell.id == *cast_source.spell
                    && matches!(spell.casting.targets, SpellTargets::PointWithin { .. })
            });
            if requires_selected_center && center_feet_from_player.is_none() {
                return Err("area spell snapshot is missing its selected center".to_owned());
            }
            let [effect] = effects.as_slice() else {
                return Err("area spell effect has an unsupported save structure".to_owned());
            };
            for area_target in targets {
                let [application] = area_target.effects.as_slice() else {
                    return Err("area spell target is missing its saving throw snapshot".to_owned());
                };
                apply_spell_effect_application(
                    state,
                    ruleset_catalog,
                    area_target.target,
                    effect,
                    application,
                    false,
                    cast_source,
                )?;
                let success = matches!(
                    application,
                    SpellEffectApplication::SavingThrow { success: true, .. }
                        | SpellEffectApplication::SavingThrowAutomaticallySucceeded { .. }
                );
                let should_push = !success
                    && (center_feet_from_player.is_some() || area_target.target != *center)
                    && push_non_center_on_failure_feet.is_some();
                match (should_push, area_target.push) {
                    (true, Some(push))
                        if Some(push.pushed_feet) == *push_non_center_on_failure_feet =>
                    {
                        apply_area_push(
                            state,
                            area_target.target,
                            *center,
                            *center_feet_from_player,
                            push,
                        )?;
                    }
                    (false, None) => {}
                    _ => {
                        return Err(
                            "area spell push snapshot does not match its save and center"
                                .to_owned(),
                        );
                    }
                }
            }
        }
        (
            SpellEffect::HitPointBudgetAreaCondition {
                radius_feet: base_radius,
                include_caster,
                dice,
                condition,
                rounds,
                ..
            },
            SpellEffectApplication::HitPointBudgetArea {
                center,
                radius_feet,
                budget_roll,
                targets,
            },
        ) => {
            let expected_center = if cast_source.spell_attack_bonus_override.is_some() {
                CombatTarget::Enemy
            } else {
                CombatTarget::Player
            };
            let expected_radius = spell_area_radius_for_cast_with_features(
                state,
                ruleset_catalog,
                cast_source.spell,
                *base_radius,
                cast_source.use_player_casting_features,
            )?;
            if *center != expected_center || *radius_feet != expected_radius {
                return Err("hit-point area snapshot does not match its caster or range".to_owned());
            }
            validate_effect_roll(budget_roll, dice, 0)?;
            let mut expected_targets = area_affected_targets(state, *center, *radius_feet, None)?;
            if !*include_caster {
                expected_targets.retain(|target| *target != *center);
            }
            if targets
                .iter()
                .map(|target| target.target)
                .ne(expected_targets.iter().copied())
            {
                return Err("hit-point area targets do not match duel geometry".to_owned());
            }
            let mut remaining_budget = i32::from(budget_roll.total);
            for area_target in targets {
                let hit_points = target_hit_points(state, ruleset_catalog, area_target.target)?.0;
                let remaining_budget_after = remaining_budget.saturating_sub(hit_points);
                let eligible = hit_points <= remaining_budget;
                if area_target.hit_points != hit_points
                    || area_target.remaining_budget_before != remaining_budget
                    || area_target.remaining_budget_after != remaining_budget_after
                    || area_target.condition_application.is_some() != eligible
                {
                    return Err(
                        "hit-point area target does not match the current pool and hit points"
                            .to_owned(),
                    );
                }
                if let Some(application) = area_target.condition_application.as_deref() {
                    let condition_effect = SpellEffect::ApplyCondition {
                        condition: condition.clone(),
                        rounds: *rounds,
                        ends_on_save: None,
                        save_timing: crate::ConditionSaveTiming::EndOfTurn,
                        damage_at_target_turn_end: None,
                        target_duration_overrides: Vec::new(),
                    };
                    apply_spell_effect_application(
                        state,
                        ruleset_catalog,
                        area_target.target,
                        &condition_effect,
                        application,
                        false,
                        cast_source,
                    )?;
                }
                remaining_budget = remaining_budget_after;
            }
        }
        _ => return Err("spell effect application does not match its typed effect".to_owned()),
    }
    Ok(())
}
