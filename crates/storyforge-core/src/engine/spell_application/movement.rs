//! Apply and validate movement and held-object effects.

use super::super::{
    CombatTarget, DiceRoll, GameState, KnockbackParameters, RulesetCatalog, SpellCastSource,
    depulso_target_check_facts, knockback_distances, pull_together_distances,
};

#[expect(
    clippy::too_many_arguments,
    reason = "drop replay checks the exact held and ground object snapshots together"
)]
pub(in crate::engine) fn apply_held_object_drop(
    state: &mut GameState,
    ruleset_catalog: &RulesetCatalog,
    slot_level: u8,
    base_distance_feet: u16,
    distance_feet_per_slot_above_base: u16,
    spell_id: &crate::ContentId,
    object: &crate::HeldDuelObject,
    distance_feet: u16,
    direction: crate::DuelObjectDirection,
    previous_held_objects: &[crate::HeldDuelObject],
    current_held_objects: &[crate::HeldDuelObject],
    previous_dropped_objects: &[crate::DroppedDuelObject],
    current_dropped_objects: &[crate::DroppedDuelObject],
) -> Result<(), String> {
    let base_spell_level = ruleset_catalog
        .spells
        .iter()
        .find(|spell| &spell.id == spell_id)
        .map(|spell| spell.level)
        .ok_or_else(|| format!("unknown spell `{spell_id}`"))?;
    let levels_above_base = slot_level.saturating_sub(base_spell_level);
    let expected_distance = base_distance_feet
        .checked_add(
            distance_feet_per_slot_above_base
                .checked_mul(u16::from(levels_above_base))
                .ok_or_else(|| "object drop distance exceeds the supported range".to_owned())?,
        )
        .ok_or_else(|| "object drop distance exceeds the supported range".to_owned())?;
    let Some(object_index) = previous_held_objects
        .iter()
        .position(|held| held.id == object.id)
    else {
        return Err("drop snapshot object was not held by the opponent".to_owned());
    };
    let mut expected_held = previous_held_objects.to_vec();
    expected_held.remove(object_index);
    let mut expected_dropped = previous_dropped_objects.to_vec();
    expected_dropped.push(crate::DroppedDuelObject {
        object: object.clone(),
        distance_from_enemy_feet: expected_distance,
        direction,
        blocked_by_opaque_covering: false,
        player_item: None,
    });
    if distance_feet != expected_distance
        || current_held_objects != expected_held
        || current_dropped_objects != expected_dropped
    {
        return Err("held-object drop snapshot does not match the spell effect".to_owned());
    }
    let combat = state
        .combat
        .as_mut()
        .ok_or_else(|| "dropping an opponent's held object requires a duel".to_owned())?;
    if combat.enemy_held_objects != previous_held_objects
        || combat.dropped_objects != previous_dropped_objects
    {
        return Err("held-object drop snapshot does not match the current duel state".to_owned());
    }
    combat.enemy_held_objects = current_held_objects.to_vec();
    combat.dropped_objects = current_dropped_objects.to_vec();
    Ok(())
}

#[expect(
    clippy::too_many_arguments,
    reason = "Depulso replay validates both checks and the held/dropped object snapshots together"
)]
pub(in crate::engine) fn apply_held_object_knockback(
    state: &mut GameState,
    ruleset_catalog: &RulesetCatalog,
    cast_source: SpellCastSource<'_>,
    parameters: KnockbackParameters,
    caster_modifier: i8,
    object: &crate::HeldDuelObject,
    caster_check: &DiceRoll,
    holder_check: &DiceRoll,
    success: bool,
    distance_feet: u16,
    previous_held_objects: &[crate::HeldDuelObject],
    current_held_objects: &[crate::HeldDuelObject],
    previous_dropped_objects: &[crate::DroppedDuelObject],
    current_dropped_objects: &[crate::DroppedDuelObject],
) -> Result<(), String> {
    if !cast_source.use_player_casting_features {
        return Err("held-object knockback requires a player spell cast".to_owned());
    }
    let combat = state
        .combat
        .as_ref()
        .ok_or_else(|| "held-object knockback requires a duel".to_owned())?;
    let (holder_modifier, caster_mode) = depulso_target_check_facts(state, ruleset_catalog)?;
    let caster_label = format!("Depulso Strength check ({caster_modifier:+})");
    validate_strength_check_roll(
        caster_check,
        &caster_label,
        i16::from(caster_modifier),
        caster_mode,
    )?;
    validate_strength_check_roll(
        holder_check,
        "Holder Strength (Athletics) check",
        i16::from(holder_modifier),
        crate::RollMode::Normal,
    )?;
    let expected_success = caster_check.total > holder_check.total;
    let (expected_distance, _, _) = knockback_distances(
        state,
        ruleset_catalog,
        cast_source.spell,
        cast_source.level,
        cast_source.casting_ability_modifier_override,
        parameters,
    )?;
    let Some(object_index) = previous_held_objects
        .iter()
        .position(|held| held.id == object.id)
    else {
        return Err("Depulso target was not held by the opponent".to_owned());
    };
    if combat.enemy_held_objects != previous_held_objects
        || combat.dropped_objects != previous_dropped_objects
        || previous_held_objects.get(object_index) != Some(object)
        || distance_feet != expected_distance
        || success != expected_success
    {
        return Err("Depulso object contest does not match the current duel".to_owned());
    }
    let mut expected_held_objects = previous_held_objects.to_vec();
    let mut expected_dropped_objects = previous_dropped_objects.to_vec();
    if expected_success {
        expected_held_objects.remove(object_index);
        expected_dropped_objects.push(crate::DroppedDuelObject {
            object: object.clone(),
            distance_from_enemy_feet: expected_distance,
            direction: crate::DuelObjectDirection::AwayFromPlayer,
            blocked_by_opaque_covering: false,
            player_item: None,
        });
    }
    if current_held_objects != expected_held_objects
        || current_dropped_objects != expected_dropped_objects
    {
        return Err("Depulso object snapshot does not match the contest result".to_owned());
    }
    let combat = state
        .combat
        .as_mut()
        .ok_or_else(|| "held-object knockback requires a duel".to_owned())?;
    combat.enemy_held_objects = current_held_objects.to_vec();
    combat.dropped_objects = current_dropped_objects.to_vec();
    Ok(())
}

#[expect(
    clippy::too_many_arguments,
    reason = "a contested knockback event must prove both rolls, the result, and the distance snapshot"
)]
pub(in crate::engine) fn apply_contested_knockback_spell_effect(
    state: &mut GameState,
    ruleset_catalog: &RulesetCatalog,
    cast_source: SpellCastSource<'_>,
    parameters: KnockbackParameters,
    caster_modifier: i8,
    caster_check: &DiceRoll,
    target_check: &DiceRoll,
    success: bool,
    snapshot: (u16, u16, u16),
) -> Result<(), String> {
    if !cast_source.use_player_casting_features {
        return Err("contested knockback requires a player spell cast".to_owned());
    }
    let (target_modifier, caster_mode) = depulso_target_check_facts(state, ruleset_catalog)?;
    let caster_label = format!("Depulso Strength check ({caster_modifier:+})");
    validate_strength_check_roll(
        caster_check,
        &caster_label,
        i16::from(caster_modifier),
        caster_mode,
    )?;
    validate_strength_check_roll(
        target_check,
        "Target Strength (Athletics) check",
        i16::from(target_modifier),
        crate::RollMode::Normal,
    )?;
    let expected_success = caster_check.total > target_check.total;
    let (expected_distance, expected_previous, expected_pushed_distance) = knockback_distances(
        state,
        ruleset_catalog,
        cast_source.spell,
        cast_source.level,
        cast_source.casting_ability_modifier_override,
        parameters,
    )?;
    let expected_pushed = if expected_success {
        expected_distance
    } else {
        0
    };
    let expected_current = if expected_success {
        expected_pushed_distance
    } else {
        expected_previous
    };
    let (pushed_feet, previous_distance_feet, current_distance_feet) = snapshot;
    let opponent = state
        .combat
        .as_mut()
        .and_then(|combat| combat.setup.opponent.as_mut())
        .ok_or_else(|| "contested knockback requires opponent distance".to_owned())?;
    if success != expected_success
        || pushed_feet != expected_pushed
        || previous_distance_feet != expected_previous
        || current_distance_feet != expected_current
        || opponent.distance_feet != expected_previous
    {
        return Err("contested knockback snapshot does not match the current duel".to_owned());
    }
    opponent.distance_feet = expected_current;
    Ok(())
}

pub(in crate::engine) fn validate_strength_check_roll(
    roll: &DiceRoll,
    label: &str,
    modifier: i16,
    mode: crate::RollMode,
) -> Result<(), String> {
    let expected_roll_count = if mode == crate::RollMode::Advantage {
        2
    } else {
        1
    };
    let valid_request = roll.request.label == label
        && roll.request.dice
            == [crate::DiceGroup {
                count: 1,
                sides: 20,
            }]
        && roll.request.modifier == modifier
        && roll.request.mode == mode
        && roll.request.drop_lowest == 0
        && roll.request.drop_highest == 0
        && roll.request.d20_floor.is_none();
    let valid_dice = roll.dice.len() == expected_roll_count
        && roll
            .dice
            .iter()
            .all(|die| die.sides == 20 && (1..=20).contains(&die.value));
    let valid_kept = match mode {
        crate::RollMode::Normal => roll.dice.first().is_some_and(|die| die.kept),
        crate::RollMode::Advantage => {
            let maximum = roll.dice.iter().map(|die| die.value).max();
            let first_maximum_index = roll.dice.iter().position(|die| Some(die.value) == maximum);
            first_maximum_index.is_some_and(|index| {
                roll.dice
                    .iter()
                    .enumerate()
                    .all(|(other_index, die)| die.kept == (other_index == index))
            })
        }
        crate::RollMode::Disadvantage => false,
    };
    let expected_total = roll
        .dice
        .iter()
        .filter(|die| die.kept)
        .try_fold(i32::from(modifier), |total, die| {
            total.checked_add(i32::from(die.value))
        })
        .ok_or_else(|| "Strength check total exceeds the supported range".to_owned())?;
    if !valid_request || !valid_dice || !valid_kept || i32::from(roll.total) != expected_total {
        return Err("Strength check roll does not match the Depulso contest".to_owned());
    }
    Ok(())
}

pub(in crate::engine) fn apply_held_object_disarm_protection(
    state: &mut GameState,
    object_id: &crate::ContentId,
    rounds: u16,
    actual_rounds: u16,
    expires_after_round: u32,
    previous_held_objects: &[crate::HeldDuelObject],
    current_held_objects: &[crate::HeldDuelObject],
) -> Result<(), String> {
    let combat = state
        .combat
        .as_mut()
        .ok_or_else(|| "protecting an opponent's held object requires a duel".to_owned())?;
    let expected_expiry = combat
        .round
        .checked_add(u32::from(rounds))
        .ok_or_else(|| "held-object protection duration exceeds the supported range".to_owned())?;
    let Some(object_index) = previous_held_objects
        .iter()
        .position(|object| &object.id == object_id)
    else {
        return Err("protection snapshot object was not held by the opponent".to_owned());
    };
    let mut expected_held_objects = previous_held_objects.to_vec();
    expected_held_objects[object_index].disarm_advantage_expires_after_round =
        Some(expected_expiry);
    if rounds == 0
        || actual_rounds != rounds
        || expires_after_round != expected_expiry
        || current_held_objects != expected_held_objects
        || combat.enemy_held_objects != previous_held_objects
    {
        return Err(
            "held-object protection snapshot does not match the current duel state".to_owned(),
        );
    }
    combat.enemy_held_objects = current_held_objects.to_vec();
    Ok(())
}

pub(in crate::engine) fn apply_knockback_spell_effect(
    state: &mut GameState,
    ruleset_catalog: &RulesetCatalog,
    cast_source: SpellCastSource<'_>,
    parameters: KnockbackParameters,
    snapshot: (u16, u16, u16),
) -> Result<(), String> {
    let (expected_pushed_feet, expected_previous_distance_feet, expected_current_distance_feet) =
        knockback_distances(
            state,
            ruleset_catalog,
            cast_source.spell,
            cast_source.level,
            cast_source.casting_ability_modifier_override,
            parameters,
        )?;
    let (pushed_feet, previous_distance_feet, current_distance_feet) = snapshot;
    if pushed_feet != expected_pushed_feet
        || previous_distance_feet != expected_previous_distance_feet
        || current_distance_feet != expected_current_distance_feet
    {
        return Err("knockback snapshot does not match the current duel state".to_owned());
    }
    let opponent = state
        .combat
        .as_mut()
        .and_then(|combat| combat.setup.opponent.as_mut())
        .ok_or_else(|| "knockback requires an active duel with opponent distance".to_owned())?;
    if opponent.distance_feet != previous_distance_feet {
        return Err("knockback snapshot does not match the current duel state".to_owned());
    }
    opponent.distance_feet = current_distance_feet;
    Ok(())
}

pub(in crate::engine) fn apply_pull_together_spell_effect(
    state: &mut GameState,
    ruleset_catalog: &RulesetCatalog,
    cast_source: SpellCastSource<'_>,
    base_feet_per_actor: u16,
    feet_per_slot_above_base: u16,
    mode: crate::PullMode,
    snapshot: (u16, u16, u16),
) -> Result<(), String> {
    let expected_snapshot = pull_together_distances(
        state,
        ruleset_catalog,
        CombatTarget::Enemy,
        cast_source.spell,
        cast_source.level,
        base_feet_per_actor,
        feet_per_slot_above_base,
        mode,
    )?;
    if snapshot != expected_snapshot {
        return Err("pull snapshot does not match the current duel state".to_owned());
    }
    let opponent = state
        .combat
        .as_mut()
        .and_then(|combat| combat.setup.opponent.as_mut())
        .ok_or_else(|| "pulling requires an active duel with opponent distance".to_owned())?;
    if opponent.distance_feet != expected_snapshot.1 {
        return Err("pull snapshot does not match the current duel state".to_owned());
    }
    opponent.distance_feet = expected_snapshot.2;
    Ok(())
}
