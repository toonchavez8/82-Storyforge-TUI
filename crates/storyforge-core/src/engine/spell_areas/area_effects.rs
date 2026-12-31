//! Resolves area spell effects against stable duel targets.

use super::super::{
    AreaTargetApplication, ChaCha8Rng, CombatTarget, DiceRoll, GameState, SpellCastSource,
    SpellEffect, SpellEffectApplication, SpellEffectResolutionContext, SpellSavingThrow,
    apply_spell_effect_application, is_concentration_spell, resolve_saving_throw,
    resolve_spell_effect_application, roll_spell_effect, take_spell_damage_bonus_dice,
    target_hit_points,
};
use super::{
    conditions::conditions_removed_by_area,
    push::{apply_area_push, area_push_application},
    targeting::{
        area_affected_targets, area_affected_targets_for_spell,
        spell_area_radius_for_cast_with_features,
    },
};
#[expect(
    clippy::too_many_lines,
    reason = "shared area rolls and each target save resolve as one replayable application"
)]
pub(in crate::engine) fn resolve_area_spell_effect(
    state: &GameState,
    context: &SpellEffectResolutionContext<'_>,
    radius_feet: u16,
    push_non_center_on_failure_feet: Option<u16>,
    center_feet_from_player: Option<u16>,
    effects: &[SpellEffect],
    rng: &mut ChaCha8Rng,
) -> Result<(SpellEffectApplication, Vec<DiceRoll>), String> {
    let radius_feet = spell_area_radius_for_cast_with_features(
        state,
        context.ruleset_catalog,
        &context.resolution.spell,
        radius_feet,
        context.use_player_casting_features,
    )?;
    let [
        SpellEffect::SavingThrow {
            ability,
            on_success,
            on_failure,
            half_damage_on_success,
            ..
        },
    ] = effects
    else {
        return Err("area spell effect has an unsupported save structure".to_owned());
    };
    // Keep control-only areas on the save path without asking for shared damage rolls.
    let condition_only_save = on_success.is_empty()
        && !on_failure.is_empty()
        && on_failure
            .iter()
            .all(|effect| matches!(effect, SpellEffect::ApplyCondition { .. }));
    if !(condition_only_save
        || crate::rules::area_save_shares_damage(on_success, on_failure) && *half_damage_on_success)
    {
        return Err("area spell save outcomes must share their damage rolls".to_owned());
    }
    let targets = area_affected_targets_for_spell(
        state,
        context.ruleset_catalog,
        &context.resolution.spell,
        context.target,
        radius_feet,
        center_feet_from_player,
        context.use_player_casting_features,
    )?;
    // A barrier protects each creature independently. Keep its interior out of
    // the target snapshot when the caster is outside and the spell is within
    // the barrier's blocked level ceiling.
    let base_spell_level = context
        .ruleset_catalog
        .spells
        .iter()
        .find(|spell| spell.id == context.resolution.spell)
        .map(|spell| spell.level)
        .ok_or_else(|| "the area spell is missing from its ruleset".to_owned())?;
    let targets: Vec<_> = targets
        .into_iter()
        .filter(|target| {
            !state.combat.as_ref().is_some_and(|combat| {
                combat.barrier_blocks_effect_from(context.caster, *target, Some(base_spell_level))
            })
        })
        .collect();
    if targets.is_empty() {
        return Ok((
            SpellEffectApplication::Area {
                center: context.target,
                center_feet_from_player,
                radius_feet,
                targets: Vec::new(),
            },
            Vec::new(),
        ));
    }
    let shared_damage_bonus_dice = if on_success.is_empty() {
        Vec::new()
    } else {
        take_spell_damage_bonus_dice(context)
    };
    let mut shared_damage_rolls = Vec::with_capacity(on_success.len());
    for (index, effect) in on_success.iter().enumerate() {
        let SpellEffect::Damage { dice, .. } = effect else {
            return Err("area spell save has an unsupported damage effect".to_owned());
        };
        let mut shared_damage_dice = dice.clone();
        if index == 0 {
            shared_damage_dice.extend(shared_damage_bonus_dice.iter().copied());
        }
        shared_damage_rolls.push(roll_spell_effect(
            context,
            "shared area damage",
            &shared_damage_dice,
            0,
            rng,
        )?);
    }
    let mut dice_rolls = shared_damage_rolls.clone();
    let mut applications = Vec::with_capacity(targets.len());
    let mut projected_state = state.clone();
    for target in targets {
        let target_context = SpellEffectResolutionContext {
            ruleset_catalog: context.ruleset_catalog,
            resolution: context.resolution,
            caster: context.caster,
            target,
            save_dc_override: context.save_dc_override,
            spell_attack_bonus_override: context.spell_attack_bonus_override,
            casting_ability_modifier_override: context.casting_ability_modifier_override,
            automatic_success_target: context.automatic_success_target,
            use_player_casting_features: context.use_player_casting_features,
            heightened_target: context.heightened_target,
            heightened_save_pending: context.heightened_save_pending,
            forceful_magic_bonus_dice: context.forceful_magic_bonus_dice,
            forceful_magic_bonus_pending: context.forceful_magic_bonus_pending,
            foresight_roll: None,
            condition_to_remove: context.condition_to_remove,
            held_object_target: context.held_object_target,
            object_drop_direction: context.object_drop_direction,
        };
        let (application, mut save_rolls) = resolve_saving_throw(
            &projected_state,
            &target_context,
            SpellSavingThrow {
                ability,
                on_success,
                on_failure,
                half_damage_on_success: *half_damage_on_success,
                shared_damage_rolls: Some(&shared_damage_rolls),
                shared_damage_bonus_dice: Some(&shared_damage_bonus_dice),
            },
            rng,
        )?;
        dice_rolls.append(&mut save_rolls);
        apply_spell_effect_application(
            &mut projected_state,
            context.ruleset_catalog,
            target,
            &effects[0],
            &application,
            false,
            SpellCastSource {
                spell: &context.resolution.spell,
                caster: context.caster,
                level: context.resolution.effective_spell_level(),
                slot_level: context.resolution.slot_level,
                resistant_level: context.resolution.resistant_spell_level(),
                save_dc_override: context.save_dc_override,
                spell_attack_bonus_override: context.spell_attack_bonus_override,
                casting_ability_modifier_override: context.casting_ability_modifier_override,
                automatic_success_target: context.automatic_success_target,
                use_player_casting_features: context.use_player_casting_features,
                foresight_roll_used: false,
            },
        )?;
        let push = match &application {
            SpellEffectApplication::SavingThrow { success: false, .. }
                if center_feet_from_player.is_some() || target != context.target =>
            {
                push_non_center_on_failure_feet
                    .map(|feet| {
                        area_push_application(
                            &projected_state,
                            target,
                            context.target,
                            center_feet_from_player,
                            feet,
                        )
                    })
                    .transpose()?
            }
            _ => None,
        };
        if let Some(push) = push {
            apply_area_push(
                &mut projected_state,
                target,
                context.target,
                center_feet_from_player,
                push,
            )?;
        }
        applications.push(AreaTargetApplication {
            target,
            effects: vec![application],
            push,
        });
    }
    Ok((
        SpellEffectApplication::Area {
            center: context.target,
            center_feet_from_player,
            radius_feet,
            targets: applications,
        },
        dice_rolls,
    ))
}

pub(in crate::engine) fn hit_point_budget_area_targets(
    state: &GameState,
    context: &SpellEffectResolutionContext<'_>,
    base_radius: u16,
    include_caster: bool,
) -> Result<(CombatTarget, u16, Vec<CombatTarget>), String> {
    let radius_feet = spell_area_radius_for_cast_with_features(
        state,
        context.ruleset_catalog,
        &context.resolution.spell,
        base_radius,
        context.use_player_casting_features,
    )?;
    let center = if context.spell_attack_bonus_override.is_some() {
        CombatTarget::Enemy
    } else {
        CombatTarget::Player
    };
    let mut targets = area_affected_targets(state, center, radius_feet, None)?;
    if !include_caster {
        targets.retain(|target| *target != center);
    }
    Ok((center, radius_feet, targets))
}

pub(in crate::engine) fn resolve_combat_area_creation(
    state: &GameState,
    context: &SpellEffectResolutionContext<'_>,
    effect: &SpellEffect,
    center_feet_from_player: Option<u16>,
) -> Result<SpellEffectApplication, String> {
    let SpellEffect::CreateCombatArea {
        kind,
        radius_feet,
        duration_rounds,
        disperses_at_wind_speed_mph,
        range_feet,
        allow_unattended_object_target,
        dispel_light_up_to_spell_level,
        blocks_spell_levels_through,
        ..
    } = effect
    else {
        return Err("the selected spell effect does not create a combat area".to_owned());
    };
    let combat = state
        .combat
        .as_ref()
        .filter(|combat| combat.outcome.is_none())
        .ok_or_else(|| "persistent combat areas require an active duel".to_owned())?;
    let center_position = center_feet_from_player
        .map(i32::from)
        .or_else(|| combat.combatant_position_feet(context.target))
        .ok_or_else(|| "the selected area center has no encounter position".to_owned())?;
    if let Some(object_id) = context.held_object_target {
        if !allow_unattended_object_target {
            return Err("this area spell cannot target an unattended object".to_owned());
        }
        let object = combat
            .dropped_objects
            .iter()
            .find(|object| object.object.id == *object_id)
            .ok_or_else(|| "the selected unattended object is no longer in the duel".to_owned())?;
        if object.blocked_by_opaque_covering {
            return Err("an opaque covering blocks Darkness from the unattended object".to_owned());
        }
        let object_center = combat
            .unattended_object_position_feet(object_id)
            .ok_or_else(|| {
                "the unattended object's position is not modeled on this duel axis".to_owned()
            })?;
        if object_center != center_position {
            return Err("the selected area center does not match the unattended object".to_owned());
        }
    }
    if center_position.unsigned_abs() > u32::from(*range_feet) {
        return Err(format!(
            "the selected area point must be within {range_feet} feet"
        ));
    }
    let radius_feet = spell_area_radius_for_cast_with_features(
        state,
        context.ruleset_catalog,
        &context.resolution.spell,
        *radius_feet,
        context.use_player_casting_features,
    )?;
    let requires_concentration = is_concentration_spell(
        context.ruleset_catalog,
        &context.resolution.spell,
        context.resolution.slot_level,
    );
    let area = crate::CombatArea {
        kind: *kind,
        source_spell: context.resolution.spell.clone(),
        center_feet_from_player: center_position,
        radius_feet,
        rounds_remaining: *duration_rounds,
        requires_concentration,
        disperses_at_wind_speed_mph: *disperses_at_wind_speed_mph,
        blocks_spell_levels_through: *blocks_spell_levels_through,
    };
    let combat = state
        .combat
        .as_ref()
        .ok_or_else(|| "persistent combat areas require an active duel".to_owned())?;
    let dispelled_conditions = conditions_removed_by_area(
        combat,
        context.ruleset_catalog,
        &area,
        *dispel_light_up_to_spell_level,
    );
    Ok(SpellEffectApplication::CombatAreaCreated {
        area,
        dispelled_conditions,
    })
}

pub(in crate::engine) fn resolve_hit_point_budget_area_condition(
    state: &GameState,
    context: &SpellEffectResolutionContext<'_>,
    effect: &SpellEffect,
    rng: &mut ChaCha8Rng,
) -> Result<(SpellEffectApplication, Vec<DiceRoll>), String> {
    let SpellEffect::HitPointBudgetAreaCondition {
        radius_feet: base_radius,
        include_caster,
        dice,
        condition,
        rounds,
        ..
    } = effect
    else {
        return Err("spell effect is not a hit-point budget area".to_owned());
    };
    let (center, radius_feet, targets) =
        hit_point_budget_area_targets(state, context, *base_radius, *include_caster)?;
    let budget_roll = roll_spell_effect(context, "hit-point budget", dice, 0, rng)?;
    let mut remaining_budget = i32::from(budget_roll.total);
    let mut projected_state = state.clone();
    let mut applications = Vec::with_capacity(targets.len());
    let cast_source = SpellCastSource {
        spell: &context.resolution.spell,
        caster: context.caster,
        level: context.resolution.effective_spell_level(),
        slot_level: context.resolution.slot_level,
        resistant_level: context.resolution.resistant_spell_level(),
        save_dc_override: context.save_dc_override,
        spell_attack_bonus_override: context.spell_attack_bonus_override,
        casting_ability_modifier_override: context.casting_ability_modifier_override,
        automatic_success_target: context.automatic_success_target,
        use_player_casting_features: context.use_player_casting_features,
        foresight_roll_used: false,
    };
    for target in targets {
        let hit_points = target_hit_points(&projected_state, context.ruleset_catalog, target)?.0;
        let remaining_budget_before = remaining_budget;
        let remaining_budget_after = remaining_budget.saturating_sub(hit_points);
        let condition_application = if hit_points <= remaining_budget_before {
            let condition_effect = SpellEffect::ApplyCondition {
                condition: condition.clone(),
                rounds: *rounds,
                ends_on_save: None,
                save_timing: crate::ConditionSaveTiming::EndOfTurn,
                damage_at_target_turn_end: None,
                target_duration_overrides: Vec::new(),
            };
            let target_context = SpellEffectResolutionContext {
                ruleset_catalog: context.ruleset_catalog,
                resolution: context.resolution,
                caster: context.caster,
                target,
                save_dc_override: context.save_dc_override,
                spell_attack_bonus_override: context.spell_attack_bonus_override,
                casting_ability_modifier_override: context.casting_ability_modifier_override,
                automatic_success_target: context.automatic_success_target,
                use_player_casting_features: context.use_player_casting_features,
                heightened_target: context.heightened_target,
                heightened_save_pending: context.heightened_save_pending,
                forceful_magic_bonus_dice: context.forceful_magic_bonus_dice,
                forceful_magic_bonus_pending: context.forceful_magic_bonus_pending,
                foresight_roll: None,
                condition_to_remove: context.condition_to_remove,
                held_object_target: context.held_object_target,
                object_drop_direction: context.object_drop_direction,
            };
            let (application, _) = resolve_spell_effect_application(
                &projected_state,
                &target_context,
                &condition_effect,
                false,
                rng,
            )?;
            apply_spell_effect_application(
                &mut projected_state,
                context.ruleset_catalog,
                target,
                &condition_effect,
                &application,
                false,
                cast_source,
            )?;
            Some(Box::new(application))
        } else {
            None
        };
        applications.push(crate::magic::HitPointBudgetTargetApplication {
            target,
            hit_points,
            remaining_budget_before,
            remaining_budget_after,
            condition_application,
        });
        remaining_budget = remaining_budget_after;
    }
    Ok((
        SpellEffectApplication::HitPointBudgetArea {
            center,
            radius_feet,
            budget_roll: budget_roll.clone(),
            targets: applications,
        },
        vec![budget_roll],
    ))
}
