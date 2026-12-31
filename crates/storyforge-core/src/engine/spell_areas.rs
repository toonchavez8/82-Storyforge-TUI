//! Resolves area spells, shared rolls, and per-target outcomes.

use super::{
    AreaPushApplication, AreaTargetApplication, ChaCha8Rng, CombatTarget, DiceRoll, GameState,
    RulesetCatalog, SpellCastSource, SpellEffect, SpellEffectApplication,
    SpellEffectResolutionContext, SpellSavingThrow, apply_spell_effect_application,
    condition_has_tag, is_concentration_spell, player_spell_targets, resolve_saving_throw,
    resolve_spell_effect_application, roll_spell_effect, take_spell_damage_bonus_dice,
    target_hit_points,
};

#[expect(
    clippy::too_many_lines,
    reason = "shared area rolls and each target save resolve as one replayable application"
)]
pub(super) fn resolve_area_spell_effect(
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

pub(super) fn hit_point_budget_area_targets(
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

pub(super) fn resolve_combat_area_creation(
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
    let dispelled_conditions = light_conditions_removed_by_area(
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

/// Returns light-emitting spell conditions removed when a Darkness area is
/// created. The duel reduces each emitter to its authored reach on the shared
/// one-dimensional combat axis; facing-aware cone geometry remains a scene
/// lighting limitation.
pub(super) fn light_conditions_removed_by_area(
    combat: &crate::CombatState,
    ruleset_catalog: &RulesetCatalog,
    area: &crate::CombatArea,
    maximum_spell_level: Option<u8>,
) -> Vec<crate::CombatCondition> {
    let Some(maximum_spell_level) = maximum_spell_level else {
        return Vec::new();
    };

    let mut light_sources = Vec::new();
    for active in &combat.conditions {
        if active.rounds_remaining == 0
            || active
                .source_spell_level
                .is_none_or(|level| level > maximum_spell_level)
        {
            continue;
        }
        let Some(light_extent_feet) =
            condition_light_extent_feet(ruleset_catalog, &active.condition)
        else {
            continue;
        };
        let (Some(source_spell), Some(position)) = (
            active.source_spell.as_ref(),
            combat.combatant_position_feet(active.target),
        ) else {
            continue;
        };
        let overlap_distance =
            u32::from(area.radius_feet).saturating_add(u32::from(light_extent_feet));
        if position.abs_diff(area.center_feet_from_player) > overlap_distance {
            continue;
        }

        let source = (active.target, source_spell.clone());
        if !light_sources.contains(&source) {
            light_sources.push(source);
        }
    }

    let mut dispelled = Vec::new();
    for active in &combat.conditions {
        // A spell may own multiple conditions on one target. Remove that
        // target-local spell bundle together, preserving persistent forms.
        let persistent_form = condition_has_tag(
            ruleset_catalog,
            &active.condition,
            crate::ConditionTag::PersistentForm,
        );
        let source_is_inside = active
            .source_spell
            .as_ref()
            .is_some_and(|spell| light_sources.contains(&(active.target, spell.clone())));
        if !persistent_form && source_is_inside {
            dispelled.push(active.clone());
        }
    }
    dispelled
}

fn condition_light_extent_feet(
    ruleset_catalog: &RulesetCatalog,
    condition: &crate::ContentId,
) -> Option<u16> {
    ruleset_catalog
        .conditions
        .iter()
        .find(|definition| definition.id == *condition)
        .and_then(|definition| {
            definition
                .tags
                .iter()
                .filter_map(|tag| match tag {
                    crate::ConditionTag::EmitsLight {
                        bright_cone_feet,
                        dim_extension_feet,
                    } => Some(bright_cone_feet.saturating_add(*dim_extension_feet)),
                    crate::ConditionTag::EmitsLightRadius {
                        bright_radius_feet,
                        dim_extension_feet,
                    } => Some(bright_radius_feet.saturating_add(*dim_extension_feet)),
                    _ => None,
                })
                .max()
        })
}

pub(super) fn resolve_hit_point_budget_area_condition(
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

pub(super) fn area_push_application(
    state: &GameState,
    target: CombatTarget,
    center: CombatTarget,
    center_feet_from_player: Option<u16>,
    pushed_feet: u16,
) -> Result<AreaPushApplication, String> {
    if matches!(
        target,
        CombatTarget::Enemy | CombatTarget::AdditionalOpponent(_)
    ) {
        let combat = state
            .combat
            .as_ref()
            .filter(|combat| combat.outcome.is_none())
            .ok_or_else(|| "area knockback requires an active duel".to_owned())?;
        let previous_position = combat
            .combatant_position_feet(target)
            .ok_or_else(|| "the pushed opponent has no encounter position".to_owned())?;
        let player_position = combat
            .combatant_position_feet(CombatTarget::Player)
            .ok_or_else(|| "the player has no encounter position".to_owned())?;
        let current_position = area_pushed_opponent_position(
            state,
            target,
            center,
            center_feet_from_player,
            pushed_feet,
        )?;
        let previous_distance_feet = u16::try_from(player_position.abs_diff(previous_position))
            .map_err(|_| "area knockback exceeds the supported duel distance".to_owned())?;
        let current_distance_feet = u16::try_from(player_position.abs_diff(current_position))
            .map_err(|_| "area knockback exceeds the supported duel distance".to_owned())?;
        return Ok(AreaPushApplication {
            pushed_feet,
            previous_distance_feet,
            current_distance_feet,
        });
    }

    let previous_distance_feet = state
        .combat
        .as_ref()
        .and_then(|combat| combat.setup.opponent.as_ref())
        .map(|opponent| opponent.distance_feet)
        .ok_or_else(|| {
            "area knockback requires an active duel with opponent distance".to_owned()
        })?;
    let current_distance_feet = previous_distance_feet
        .checked_add(pushed_feet)
        .ok_or_else(|| "area knockback exceeds the supported duel distance".to_owned())?;
    Ok(AreaPushApplication {
        pushed_feet,
        previous_distance_feet,
        current_distance_feet,
    })
}

pub(super) fn apply_area_push(
    state: &mut GameState,
    target: CombatTarget,
    center: CombatTarget,
    center_feet_from_player: Option<u16>,
    snapshot: AreaPushApplication,
) -> Result<(), String> {
    if (center_feet_from_player.is_none() && target == center) || snapshot.pushed_feet == 0 {
        return Err(
            "area knockback must move a non-center target by a positive distance".to_owned(),
        );
    }
    let expected = area_push_application(
        state,
        target,
        center,
        center_feet_from_player,
        snapshot.pushed_feet,
    )?;
    if snapshot != expected {
        return Err("area knockback snapshot does not match the current duel state".to_owned());
    }
    if matches!(
        target,
        CombatTarget::Enemy | CombatTarget::AdditionalOpponent(_)
    ) {
        let current_position = area_pushed_opponent_position(
            state,
            target,
            center,
            center_feet_from_player,
            snapshot.pushed_feet,
        )?;
        let combat = state
            .combat
            .as_mut()
            .ok_or_else(|| "area knockback requires an active duel".to_owned())?;
        let battlefield_actor = match target {
            CombatTarget::Enemy => crate::BattlefieldActor::Opponent,
            CombatTarget::AdditionalOpponent(id) => crate::BattlefieldActor::AdditionalOpponent(id),
            CombatTarget::Player | CombatTarget::Ally(_) => {
                return Err("area knockback target is not an opponent".to_owned());
            }
        };
        if let Some(field) = combat.battlefield.as_mut() {
            field.positions.insert(battlefield_actor, current_position);
        }
        match target {
            CombatTarget::Enemy => {
                let opponent = combat
                    .setup
                    .opponent
                    .as_mut()
                    .ok_or_else(|| "the pushed opponent is no longer in the duel".to_owned())?;
                opponent.distance_feet = snapshot.current_distance_feet;
            }
            CombatTarget::AdditionalOpponent(id) => {
                let opponent = combat
                    .setup
                    .additional_opponents
                    .iter_mut()
                    .find(|opponent| opponent.id == id)
                    .ok_or_else(|| "the pushed opponent is no longer in the duel".to_owned())?;
                opponent.position_feet = current_position;
                opponent.targeting.distance_feet = snapshot.current_distance_feet;
            }
            CombatTarget::Player | CombatTarget::Ally(_) => {
                return Err("area knockback target is not an opponent".to_owned());
            }
        }
        return Ok(());
    }
    let opponent = state
        .combat
        .as_mut()
        .and_then(|combat| combat.setup.opponent.as_mut())
        .ok_or_else(|| {
            "area knockback requires an active duel with opponent distance".to_owned()
        })?;
    opponent.distance_feet = snapshot.current_distance_feet;
    Ok(())
}

/// Moves a visible opponent along the duel axis, away from the area center.
///
/// The model has one spatial axis, so a creature sharing the center's exact
/// coordinate has no represented direction in which to move.
fn area_pushed_opponent_position(
    state: &GameState,
    target: CombatTarget,
    center: CombatTarget,
    center_feet_from_player: Option<u16>,
    pushed_feet: u16,
) -> Result<i32, String> {
    let combat = state
        .combat
        .as_ref()
        .filter(|combat| combat.outcome.is_none())
        .ok_or_else(|| "area knockback requires an active duel".to_owned())?;
    let target_position = combat
        .combatant_position_feet(target)
        .ok_or_else(|| "the pushed opponent has no encounter position".to_owned())?;
    let center_position = center_feet_from_player
        .map(i32::from)
        .or_else(|| combat.combatant_position_feet(center))
        .ok_or_else(|| "the area center has no encounter position".to_owned())?;
    let direction = match target_position.cmp(&center_position) {
        std::cmp::Ordering::Less => -1,
        std::cmp::Ordering::Greater => 1,
        std::cmp::Ordering::Equal => {
            return Err(
                "an opponent sharing the area center's duel-axis position cannot be pushed"
                    .to_owned(),
            );
        }
    };
    let current_position = target_position
        .checked_add(direction * i32::from(pushed_feet))
        .ok_or_else(|| "area knockback exceeds the supported duel position".to_owned())?;
    if !(-65_535..=65_535).contains(&current_position) {
        return Err("area knockback exceeds the supported duel position".to_owned());
    }
    Ok(current_position)
}

pub(super) fn area_affected_targets_for_spell(
    state: &GameState,
    ruleset_catalog: &RulesetCatalog,
    spell_id: &crate::ContentId,
    center: CombatTarget,
    radius_feet: u16,
    center_feet_from_player: Option<u16>,
    use_player_casting_features: bool,
) -> Result<Vec<CombatTarget>, String> {
    let targets = ruleset_catalog
        .spells
        .iter()
        .find(|spell| &spell.id == spell_id)
        .map(|spell| {
            if use_player_casting_features {
                player_spell_targets(state, ruleset_catalog, spell).ok_or_else(|| {
                    "the spell's extended range exceeds the supported distance".to_owned()
                })
            } else {
                Ok(spell.casting.targets)
            }
        })
        .transpose()?;
    let point_range = match targets {
        Some(crate::SpellTargets::PointWithin { feet }) => Some(feet),
        _ => None,
    };
    let Some(range) = point_range else {
        return area_affected_targets(state, center, radius_feet, center_feet_from_player);
    };
    let point = center_feet_from_player.unwrap_or(0);
    if center != CombatTarget::Player || point > range || !point.is_multiple_of(5) {
        return Err(format!(
            "the area center must be a 5-foot point within {range} feet"
        ));
    }
    let combat = state
        .combat
        .as_ref()
        .filter(|combat| combat.outcome.is_none())
        .ok_or_else(|| "area spells require an active duel".to_owned())?;
    let point = i32::from(point);
    let mut targets = Vec::new();
    let candidates = std::iter::once(CombatTarget::Player)
        .chain(std::iter::once(CombatTarget::Enemy))
        .chain(
            combat
                .setup
                .additional_opponents
                .iter()
                .map(|opponent| CombatTarget::AdditionalOpponent(opponent.id)),
        );
    for target in candidates {
        if combat
            .combatant_position_feet(target)
            .is_some_and(|position| position.abs_diff(point) <= u32::from(radius_feet))
        {
            targets.push(target);
        }
    }
    Ok(targets)
}

pub(super) fn area_affected_targets(
    state: &GameState,
    center: CombatTarget,
    radius_feet: u16,
    center_feet_from_player: Option<u16>,
) -> Result<Vec<CombatTarget>, String> {
    let combat = state
        .combat
        .as_ref()
        .filter(|combat| combat.outcome.is_none())
        .ok_or_else(|| "area spells require an active duel".to_owned())?;
    let opponent = combat
        .setup
        .opponent
        .ok_or_else(|| "area spells require a modeled duel opponent".to_owned())?;
    if let Some(center_feet) = center_feet_from_player {
        if center_feet == 0 || center_feet >= opponent.distance_feet || center_feet % 5 != 0 {
            return Err(
                "an empty area center must be a 5-foot point between the combatants".to_owned(),
            );
        }
        let point = i32::from(center_feet);
        let candidates = std::iter::once(CombatTarget::Player)
            .chain(std::iter::once(CombatTarget::Enemy))
            .chain(
                combat
                    .setup
                    .additional_opponents
                    .iter()
                    .map(|opponent| CombatTarget::AdditionalOpponent(opponent.id)),
            );
        let targets = candidates
            .filter(|target| {
                combat
                    .combatant_position_feet(*target)
                    .is_some_and(|position| position.abs_diff(point) <= u32::from(radius_feet))
            })
            .collect();
        Ok(targets)
    } else {
        let center_position = combat
            .combatant_position_feet(center)
            .ok_or_else(|| "the selected area center has no encounter position".to_owned())?;
        let mut targets = vec![center];
        for target in std::iter::once(CombatTarget::Player)
            .chain(std::iter::once(CombatTarget::Enemy))
            .chain(
                combat
                    .setup
                    .additional_opponents
                    .iter()
                    .map(|opponent| CombatTarget::AdditionalOpponent(opponent.id)),
            )
        {
            if target != center
                && combat
                    .combatant_position_feet(target)
                    .is_some_and(|position| {
                        position.abs_diff(center_position) <= u32::from(radius_feet)
                    })
            {
                targets.push(target);
            }
        }
        Ok(targets)
    }
}

#[cfg(test)]
pub(super) fn spell_area_radius_for_cast(
    state: &GameState,
    ruleset_catalog: &RulesetCatalog,
    spell_id: &crate::ContentId,
    base_radius_feet: u16,
) -> Result<u16, String> {
    spell_area_radius_for_cast_with_features(
        state,
        ruleset_catalog,
        spell_id,
        base_radius_feet,
        true,
    )
}

pub(super) fn spell_area_radius_for_cast_with_features(
    state: &GameState,
    ruleset_catalog: &RulesetCatalog,
    spell_id: &crate::ContentId,
    base_radius_feet: u16,
    use_player_casting_features: bool,
) -> Result<u16, String> {
    if !use_player_casting_features {
        return Ok(base_radius_feet);
    }
    let spell = ruleset_catalog
        .spells
        .iter()
        .find(|spell| &spell.id == spell_id)
        .ok_or_else(|| format!("spell {spell_id} is missing from the active ruleset"))?;
    if !spell.school.eq_ignore_ascii_case("Charms") {
        return Ok(base_radius_feet);
    }
    let character = state.character.as_ref().ok_or_else(|| {
        "area spell casting requires an installed ruleset-aware character".to_owned()
    })?;
    let doubles_area = ruleset_catalog
        .features
        .iter()
        .filter(|feature| character.features.contains(&feature.id))
        .flat_map(|feature| &feature.effects)
        .any(|effect| matches!(effect, crate::AtomicEffect::DoubleCharmAreaSize));
    if doubles_area {
        base_radius_feet
            .checked_mul(2)
            .ok_or_else(|| "doubled Charm area radius exceeds the supported range".to_owned())
    } else {
        Ok(base_radius_feet)
    }
}

pub(super) fn area_target_damage_rolls(target: &AreaTargetApplication) -> Option<Vec<&DiceRoll>> {
    let [
        SpellEffectApplication::SavingThrow { effects, .. }
        | SpellEffectApplication::SavingThrowAutomaticallySucceeded { effects, .. },
    ] = target.effects.as_slice()
    else {
        return None;
    };
    let rolls: Vec<_> = effects
        .iter()
        .filter_map(|effect| match effect {
            SpellEffectApplication::Damage { roll, .. } => Some(roll),
            _ => None,
        })
        .collect();
    (!rolls.is_empty()).then_some(rolls)
}
