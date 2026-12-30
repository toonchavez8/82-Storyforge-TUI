//! Plan spell movement and held-object effects.

use super::{
    Ability, ChaCha8Rng, CombatTarget, DiceGroup, DiceRoll, DiceRollRequest, GameState,
    KnockbackParameters, RulesetCatalog, SpellEffectApplication, SpellEffectResolutionContext,
    active_condition_definitions, apply_exhaustion_d20_penalty, apply_exhaustion_roll_mode,
    apply_save_disadvantage, armor_impairs_ability, exhaustion_effects_for_target,
    roll_attack_with_mode, roll_dice, spellcasting_ability_modifier,
};

#[expect(
    clippy::too_many_arguments,
    reason = "knockback resolution carries the source distance terms and target-contest policy together"
)]
pub(super) fn resolve_knockback_spell_effect(
    state: &GameState,
    context: &SpellEffectResolutionContext<'_>,
    base_feet: u16,
    casting_modifier_multiplier: u8,
    feet_per_spell_level_above_base: u16,
    allow_held_object_target: bool,
    contest_strength_modifier: Option<i8>,
    rng: &mut ChaCha8Rng,
) -> Result<(SpellEffectApplication, Option<DiceRoll>), String> {
    let parameters = KnockbackParameters {
        base_feet,
        casting_modifier_multiplier,
        feet_per_spell_level_above_base,
    };
    if let Some(object_id) = context.held_object_target {
        if !allow_held_object_target {
            return Err("this knockback spell cannot target a held object".to_owned());
        }
        let caster_modifier = contest_strength_modifier.ok_or_else(|| {
            "held-object knockback requires a configured Strength contest".to_owned()
        })?;
        return resolve_held_object_knockback_spell_effect(
            state,
            context,
            object_id,
            parameters,
            caster_modifier,
            rng,
        );
    }
    if let Some(caster_modifier) = contest_strength_modifier {
        return resolve_contested_knockback_spell_effect(
            state,
            context,
            parameters,
            caster_modifier,
            rng,
        );
    }
    let (pushed_feet, previous_distance_feet, current_distance_feet) = knockback_distances(
        state,
        context.ruleset_catalog,
        &context.resolution.spell,
        context.resolution.effective_spell_level(),
        context.casting_ability_modifier_override,
        parameters,
    )?;
    Ok((
        SpellEffectApplication::KnockbackResolved {
            target: context.target,
            pushed_feet,
            previous_distance_feet,
            current_distance_feet,
        },
        None,
    ))
}

pub(super) fn resolve_pull_together_spell_effect(
    state: &GameState,
    context: &SpellEffectResolutionContext<'_>,
    base_feet_per_actor: u16,
    feet_per_slot_above_base: u16,
    mode: crate::PullMode,
) -> Result<(SpellEffectApplication, Option<DiceRoll>), String> {
    let (pulled_feet, previous_distance_feet, current_distance_feet) = pull_together_distances(
        state,
        context.ruleset_catalog,
        context.target,
        &context.resolution.spell,
        context.resolution.effective_spell_level(),
        base_feet_per_actor,
        feet_per_slot_above_base,
        mode,
    )?;
    Ok((
        SpellEffectApplication::PullResolved {
            target: context.target,
            pulled_feet,
            previous_distance_feet,
            current_distance_feet,
        },
        None,
    ))
}

pub(super) fn depulso_target_check_facts(
    state: &GameState,
    ruleset_catalog: &RulesetCatalog,
) -> Result<(i8, crate::RollMode), String> {
    let combat = state
        .combat
        .as_ref()
        .ok_or_else(|| "Depulso's Strength contest requires a duel".to_owned())?;
    let strength = ruleset_catalog
        .abilities
        .iter()
        .find(|ability| ability.id.as_str() == "core.ability.strength")
        .ok_or_else(|| "the ruleset does not define Strength".to_owned())?;
    if !ruleset_catalog
        .skills
        .iter()
        .any(|skill| skill.title.eq_ignore_ascii_case("Athletics") && skill.ability == strength.id)
    {
        return Err("the ruleset does not define Strength (Athletics)".to_owned());
    }
    let target_modifier = combat
        .setup
        .enemy_ability_check_modifiers
        .get(&strength.id)
        .copied()
        .ok_or_else(|| {
            "the opponent needs an authored Strength (Athletics) check modifier".to_owned()
        })?;
    let size = combat
        .setup
        .opponent
        .and_then(|opponent| opponent.size)
        .ok_or_else(|| "Depulso's Strength contest requires the target's size".to_owned())?;
    let caster_mode = if size <= crate::CreatureSize::Medium {
        crate::RollMode::Advantage
    } else {
        crate::RollMode::Normal
    };
    Ok((target_modifier, caster_mode))
}

pub(super) fn roll_depulso_contest(
    state: &GameState,
    ruleset: &RulesetCatalog,
    caster_modifier: i8,
    target_modifier: i8,
    caster_mode: crate::RollMode,
    target_label: &str,
    rng: &mut ChaCha8Rng,
) -> Result<(DiceRoll, DiceRoll), String> {
    let caster_label = format!("Depulso Strength check ({caster_modifier:+})");
    let caster_exhaustion = exhaustion_effects_for_target(state, ruleset, CombatTarget::Player);
    let caster_modifier =
        apply_exhaustion_d20_penalty(i16::from(caster_modifier), caster_exhaustion)?;
    let caster_mode = apply_save_disadvantage(
        caster_mode,
        caster_exhaustion.attack_and_save_disadvantage
            || caster_exhaustion.ability_check_disadvantage
            || armor_impairs_ability(state, ruleset, Ability::Strength),
    );
    let target_exhaustion = exhaustion_effects_for_target(state, ruleset, CombatTarget::Enemy);
    let target_modifier =
        apply_exhaustion_d20_penalty(i16::from(target_modifier), target_exhaustion)?;
    let target_mode = apply_exhaustion_roll_mode(crate::RollMode::Normal, target_exhaustion, true);
    let caster_check = roll_attack_with_mode(rng, &caster_label, caster_modifier, caster_mode)
        .ok_or_else(|| "the caster's Depulso Strength check could not be rolled".to_owned())?;
    let target_check = roll_attack_with_mode(rng, target_label, target_modifier, target_mode)
        .ok_or_else(|| "the target's Strength (Athletics) check could not be rolled".to_owned())?;
    Ok((caster_check, target_check))
}

pub(super) fn resolve_contested_knockback_spell_effect(
    state: &GameState,
    context: &SpellEffectResolutionContext<'_>,
    parameters: KnockbackParameters,
    caster_modifier: i8,
    rng: &mut ChaCha8Rng,
) -> Result<(SpellEffectApplication, Option<DiceRoll>), String> {
    if context.target != CombatTarget::Enemy || !context.use_player_casting_features {
        return Err("Depulso's creature contest can only target the duel opponent".to_owned());
    }
    let (target_modifier, caster_mode) =
        depulso_target_check_facts(state, context.ruleset_catalog)?;
    let (expected_pushed_feet, previous_distance_feet, pushed_distance_feet) = knockback_distances(
        state,
        context.ruleset_catalog,
        &context.resolution.spell,
        context.resolution.effective_spell_level(),
        context.casting_ability_modifier_override,
        parameters,
    )?;
    let (caster_check, target_check) = roll_depulso_contest(
        state,
        context.ruleset_catalog,
        caster_modifier,
        target_modifier,
        caster_mode,
        "Target Strength (Athletics) check",
        rng,
    )?;
    let success = caster_check.total > target_check.total;
    let pushed_feet = if success { expected_pushed_feet } else { 0 };
    let current_distance_feet = if success {
        pushed_distance_feet
    } else {
        previous_distance_feet
    };
    Ok((
        SpellEffectApplication::ContestedKnockbackResolved {
            target: context.target,
            caster_check,
            target_check,
            success,
            pushed_feet,
            previous_distance_feet,
            current_distance_feet,
        },
        None,
    ))
}

pub(super) fn resolve_held_object_knockback_spell_effect(
    state: &GameState,
    context: &SpellEffectResolutionContext<'_>,
    object_id: &crate::ContentId,
    parameters: KnockbackParameters,
    caster_modifier: i8,
    rng: &mut ChaCha8Rng,
) -> Result<(SpellEffectApplication, Option<DiceRoll>), String> {
    if context.target != CombatTarget::Enemy || !context.use_player_casting_features {
        return Err("held-object knockback can only target the duel opponent".to_owned());
    }
    let combat = state
        .combat
        .as_ref()
        .ok_or_else(|| "held-object knockback requires a duel".to_owned())?;
    let object_index = combat
        .enemy_held_objects
        .iter()
        .position(|object| object.id == *object_id)
        .ok_or_else(|| "the selected object is not held by the opponent".to_owned())?;
    let (holder_modifier, caster_mode) =
        depulso_target_check_facts(state, context.ruleset_catalog)?;
    let (distance_feet, _, _) = knockback_distances(
        state,
        context.ruleset_catalog,
        &context.resolution.spell,
        context.resolution.effective_spell_level(),
        context.casting_ability_modifier_override,
        parameters,
    )?;
    let (caster_check, holder_check) = roll_depulso_contest(
        state,
        context.ruleset_catalog,
        caster_modifier,
        holder_modifier,
        caster_mode,
        "Holder Strength (Athletics) check",
        rng,
    )?;
    let success = caster_check.total > holder_check.total;
    let object = combat.enemy_held_objects[object_index].clone();
    let previous_held_objects = combat.enemy_held_objects.clone();
    let mut current_held_objects = previous_held_objects.clone();
    let previous_dropped_objects = combat.dropped_objects.clone();
    let mut current_dropped_objects = previous_dropped_objects.clone();
    if success {
        current_held_objects.remove(object_index);
        current_dropped_objects.push(crate::DroppedDuelObject {
            object: object.clone(),
            distance_from_enemy_feet: distance_feet,
            direction: crate::DuelObjectDirection::AwayFromPlayer,
            blocked_by_opaque_covering: false,
            player_item: None,
        });
    }
    Ok((
        SpellEffectApplication::HeldObjectKnockbackResolved {
            target: context.target,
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
        None,
    ))
}

pub(super) fn resolve_held_object_drop(
    state: &GameState,
    context: &SpellEffectResolutionContext<'_>,
    base_distance_feet: u16,
    distance_feet_per_slot_above_base: u16,
    rng: &mut ChaCha8Rng,
) -> Result<(SpellEffectApplication, Option<DiceRoll>), String> {
    if context.target != CombatTarget::Enemy || !context.use_player_casting_features {
        return Err("this held-object drop can only target the duel opponent".to_owned());
    }
    let combat = state
        .combat
        .as_ref()
        .ok_or_else(|| "dropping an opponent's held object requires a duel".to_owned())?;
    if combat.enemy_held_objects.is_empty() {
        if context.held_object_target.is_some() {
            return Err("the selected object is not held by the opponent".to_owned());
        }
        return Ok((
            SpellEffectApplication::HeldObjectDropHadNoTargetObject {
                target: context.target,
            },
            None,
        ));
    }
    let object_index = match context.held_object_target {
        Some(object_id) => combat
            .enemy_held_objects
            .iter()
            .position(|object| object.id == *object_id)
            .ok_or_else(|| "the selected object is not held by the opponent".to_owned())?,
        None if combat.enemy_held_objects.len() == 1 => 0,
        None => return Err("choose which held object the spell should drop".to_owned()),
    };
    let base_spell_level = context
        .ruleset_catalog
        .spells
        .iter()
        .find(|spell| spell.id == context.resolution.spell)
        .map(|spell| spell.level)
        .ok_or_else(|| format!("unknown spell `{}`", context.resolution.spell))?;
    let slot_level = context.resolution.slot_level.unwrap_or(base_spell_level);
    if context.object_drop_direction.is_some() && slot_level <= base_spell_level {
        return Err(
            "a chosen drop direction requires a slot above the spell's base level".to_owned(),
        );
    }
    let levels_above_base = slot_level.saturating_sub(base_spell_level);
    let distance_feet = base_distance_feet
        .checked_add(
            distance_feet_per_slot_above_base
                .checked_mul(u16::from(levels_above_base))
                .ok_or_else(|| "object drop distance exceeds the supported range".to_owned())?,
        )
        .ok_or_else(|| "object drop distance exceeds the supported range".to_owned())?;
    let (direction, direction_roll) = if let Some(direction) = context.object_drop_direction {
        (direction, None)
    } else {
        let roll = roll_dice(
            rng,
            &DiceRollRequest {
                label: "Expelliarmus drop direction".to_owned(),
                dice: vec![DiceGroup { count: 1, sides: 8 }],
                modifier: 0,
                mode: crate::RollMode::Normal,
                drop_lowest: 0,
                drop_highest: 0,
                d20_floor: None,
            },
        )
        .ok_or_else(|| "the object direction could not be rolled".to_owned())?;
        let direction = duel_object_direction_from_roll(roll.total)
            .ok_or_else(|| "the object direction roll was outside 1–8".to_owned())?;
        (direction, Some(roll))
    };
    let object = combat.enemy_held_objects[object_index].clone();
    let previous_held_objects = combat.enemy_held_objects.clone();
    let mut current_held_objects = previous_held_objects.clone();
    current_held_objects.remove(object_index);
    let previous_dropped_objects = combat.dropped_objects.clone();
    let mut current_dropped_objects = previous_dropped_objects.clone();
    current_dropped_objects.push(crate::DroppedDuelObject {
        object: object.clone(),
        distance_from_enemy_feet: distance_feet,
        direction,
        blocked_by_opaque_covering: false,
        player_item: None,
    });
    Ok((
        SpellEffectApplication::HeldObjectDropped {
            target: context.target,
            object,
            distance_feet,
            direction,
            previous_held_objects,
            current_held_objects,
            previous_dropped_objects,
            current_dropped_objects,
        },
        direction_roll,
    ))
}

pub(super) fn resolve_held_object_disarm_protection(
    state: &GameState,
    context: &SpellEffectResolutionContext<'_>,
    rounds: u16,
) -> Result<(SpellEffectApplication, Option<DiceRoll>), String> {
    if context.target != CombatTarget::Enemy || !context.use_player_casting_features {
        return Err("this held-object protection can only target the duel opponent".to_owned());
    }
    let combat = state
        .combat
        .as_ref()
        .ok_or_else(|| "protecting an opponent's held object requires a duel".to_owned())?;
    let object_index = match context.held_object_target {
        Some(object_id) => combat
            .enemy_held_objects
            .iter()
            .position(|object| object.id == *object_id)
            .ok_or_else(|| "the selected object is not held by the opponent".to_owned())?,
        None if combat.enemy_held_objects.len() == 1 => 0,
        None if combat.enemy_held_objects.is_empty() => {
            return Err("the opponent is not holding an object to protect".to_owned());
        }
        None => return Err("choose which held object the spell should protect".to_owned()),
    };
    let expires_after_round = combat
        .round
        .checked_add(u32::from(rounds))
        .ok_or_else(|| "held-object protection duration exceeds the supported range".to_owned())?;
    let previous_held_objects = combat.enemy_held_objects.clone();
    let mut current_held_objects = previous_held_objects.clone();
    let object = &mut current_held_objects[object_index];
    object.disarm_advantage_expires_after_round = Some(expires_after_round);
    Ok((
        SpellEffectApplication::HeldObjectDisarmProtectionApplied {
            target: context.target,
            object_id: object.id.clone(),
            rounds,
            expires_after_round,
            previous_held_objects,
            current_held_objects,
        },
        None,
    ))
}

pub(super) fn duel_object_direction_from_roll(roll: i16) -> Option<crate::DuelObjectDirection> {
    match roll {
        1 => Some(crate::DuelObjectDirection::North),
        2 => Some(crate::DuelObjectDirection::NorthEast),
        3 => Some(crate::DuelObjectDirection::East),
        4 => Some(crate::DuelObjectDirection::SouthEast),
        5 => Some(crate::DuelObjectDirection::South),
        6 => Some(crate::DuelObjectDirection::SouthWest),
        7 => Some(crate::DuelObjectDirection::West),
        8 => Some(crate::DuelObjectDirection::NorthWest),
        _ => None,
    }
}

pub(super) fn knockback_distances(
    state: &GameState,
    ruleset_catalog: &RulesetCatalog,
    spell_id: &crate::ContentId,
    effective_spell_level: u8,
    casting_ability_modifier_override: Option<i16>,
    parameters: KnockbackParameters,
) -> Result<(u16, u16, u16), String> {
    let base_spell_level = ruleset_catalog
        .spells
        .iter()
        .find(|spell| &spell.id == spell_id)
        .map(|spell| spell.level)
        .ok_or_else(|| format!("unknown spell `{spell_id}`"))?;
    let modifier = casting_ability_modifier_override
        .map_or_else(|| spellcasting_ability_modifier(state, ruleset_catalog), Ok)?;
    let levels_above_base = effective_spell_level.saturating_sub(base_spell_level);
    let total_feet = i64::from(parameters.base_feet)
        + i64::from(modifier) * i64::from(parameters.casting_modifier_multiplier)
        + i64::from(parameters.feet_per_spell_level_above_base) * i64::from(levels_above_base);
    let pushed_feet = u16::try_from(total_feet.max(0))
        .map_err(|_| "knockback distance exceeds the supported range".to_owned())?;
    let previous_distance_feet = state
        .combat
        .as_ref()
        .and_then(|combat| combat.setup.opponent.as_ref())
        .map(|opponent| opponent.distance_feet)
        .ok_or_else(|| "knockback requires an active duel with opponent distance".to_owned())?;
    let current_distance_feet = previous_distance_feet
        .checked_add(pushed_feet)
        .ok_or_else(|| "knockback exceeds the supported duel distance".to_owned())?;
    Ok((pushed_feet, previous_distance_feet, current_distance_feet))
}

#[expect(
    clippy::too_many_arguments,
    reason = "pull distance depends on the spell level, selected target, movement restrictions, and pull mode"
)]
pub(super) fn pull_together_distances(
    state: &GameState,
    ruleset_catalog: &RulesetCatalog,
    target: CombatTarget,
    spell_id: &crate::ContentId,
    effective_spell_level: u8,
    base_feet_per_actor: u16,
    feet_per_slot_above_base: u16,
    mode: crate::PullMode,
) -> Result<(u16, u16, u16), String> {
    if target != CombatTarget::Enemy {
        return Err("pulling requires a visible duel opponent target".to_owned());
    }
    let combat = state
        .combat
        .as_ref()
        .ok_or_else(|| "pulling requires an active duel".to_owned())?;
    let previous_distance_feet = combat
        .setup
        .opponent
        .as_ref()
        .map(|opponent| opponent.distance_feet)
        .ok_or_else(|| "pulling requires opponent distance".to_owned())?;
    let base_spell_level = ruleset_catalog
        .spells
        .iter()
        .find(|spell| &spell.id == spell_id)
        .map(|spell| spell.level)
        .ok_or_else(|| format!("unknown spell `{spell_id}`"))?;
    let levels_above_base = effective_spell_level.saturating_sub(base_spell_level);
    let feet_per_actor = u32::from(base_feet_per_actor)
        + u32::from(feet_per_slot_above_base) * u32::from(levels_above_base);
    let caster_is_stopped =
        active_condition_definitions(&combat.conditions, ruleset_catalog, CombatTarget::Player)
            .any(|condition| {
                condition.movement_restriction == Some(crate::MovementRestriction::Stopped)
            });
    let target_is_stopped =
        active_condition_definitions(&combat.conditions, ruleset_catalog, CombatTarget::Enemy).any(
            |condition| condition.movement_restriction == Some(crate::MovementRestriction::Stopped),
        );
    let any_movement_allowed = match mode {
        crate::PullMode::BothOrAvailable => !(caster_is_stopped && target_is_stopped),
        crate::PullMode::CasterOnly => !caster_is_stopped,
    };
    let maximum_pull = if any_movement_allowed {
        feet_per_actor * 2
    } else {
        0
    };
    let pulled_feet = u16::try_from(maximum_pull.min(u32::from(previous_distance_feet)))
        .map_err(|_| "pull distance exceeds the supported range".to_owned())?;
    let current_distance_feet = previous_distance_feet - pulled_feet;
    Ok((pulled_feet, previous_distance_feet, current_distance_feet))
}
