//! Resolve movement effects and enemy attack rolls.

use super::{
    ChaCha8Rng, CombatActor, CombatState, CombatTarget, DiceRollRequest, EnemyAttackRoll,
    GameEvent, GameState, ResolvedMovementCondition, RulesetCatalog, TypedDamageAdjustment,
    ability_name, apply_exhaustion_d20_penalty, attack_hits, combat_attack_roll_mode,
    condition_spell_save_mode, damage_after_typed_adjustments, exhaustion_effects_for_target,
    foresight_pool_size, mark_saving_throw_penalty_spent, pending_saving_throw_penalty,
    player_has_condition_tag, project_condition_change, protection_reaction_available,
    roll_attack_with_mode, roll_concentration_save, roll_dice, roll_saving_throw_penalty,
    spell_damage_adjustments, spell_save_dc, target_hit_points,
    target_saving_throw_state_with_conditions, typed_damage_adjustments,
};

pub(super) fn append_movement_condition_save(
    events: &mut Vec<GameEvent>,
    state: &GameState,
    combat: &mut CombatState,
    target: CombatTarget,
    ruleset: &RulesetCatalog,
    rng: &mut ChaCha8Rng,
    triggered: &ResolvedMovementCondition,
) -> Result<(), String> {
    let dc = triggered
        .active
        .save_dc
        .map_or_else(|| spell_save_dc(state, ruleset), Ok)?;
    let (base_modifier, auto_failed) = target_saving_throw_state_with_conditions(
        state,
        ruleset,
        target,
        &triggered.trigger.ability,
        &combat.conditions,
    )?;
    let pending_penalty = pending_saving_throw_penalty(&combat.conditions, ruleset, target);
    let penalty_roll = pending_penalty
        .as_ref()
        .map(|(condition, sides)| {
            let title = ruleset
                .conditions
                .iter()
                .find(|definition| definition.id == *condition)
                .map_or(condition.as_str(), |definition| definition.title.as_str());
            roll_saving_throw_penalty(rng, &format!("{title}: saving throw penalty"), *sides)
                .map(Box::new)
        })
        .transpose()?;
    let penalty_total = penalty_roll.as_ref().map_or(0, |roll| roll.total);
    let modifier = base_modifier
        .checked_sub(penalty_total)
        .ok_or_else(|| "saving throw penalty exceeds the supported modifier".to_owned())?;
    let mode = condition_spell_save_mode(
        state,
        &combat.conditions,
        ruleset,
        &triggered.active,
        &triggered.trigger.ability,
        true,
    );
    let label = format!(
        "{}: movement {} save",
        triggered.title,
        ability_name(ruleset, &triggered.trigger.ability)
    );
    if let Some(penalty) = penalty_roll.as_deref() {
        events.push(GameEvent::DiceRolled {
            roll: Box::new(penalty.clone()),
        });
    }
    let roll = roll_attack_with_mode(rng, &label, modifier, mode)
        .ok_or_else(|| "the movement-triggered saving throw could not be rolled".to_owned())?;
    let success = !auto_failed && roll.total >= i16::from(dc);
    events.push(GameEvent::DiceRolled {
        roll: Box::new(roll.clone()),
    });
    events.push(GameEvent::CombatConditionMovementSaveResolved {
        target,
        condition: triggered.active.condition.clone(),
        roll: Box::new(roll),
        dc,
        penalty_condition: pending_penalty
            .as_ref()
            .map(|(condition, _)| condition.clone()),
        penalty_roll,
        success,
    });
    if let Some((condition, _)) = pending_penalty {
        mark_saving_throw_penalty_spent(&mut combat.conditions, target, &condition);
    }
    if success {
        return Ok(());
    }
    append_movement_condition_failure(events, state, combat, target, ruleset, rng, triggered)
}

/// Inputs shared by an ordinary movement save and its optional Foresight pause.
pub(super) struct MovementSaveContext<'a> {
    pub(super) state: &'a GameState,
    pub(super) combat: &'a mut CombatState,
    pub(super) target: CombatTarget,
    pub(super) ruleset: &'a RulesetCatalog,
    pub(super) rng: &'a mut ChaCha8Rng,
}

/// Offers Foresight before an added opponent's movement save when it is legal.
///
/// The penalty die is rolled and stored before the prompt, so resuming the save
/// consumes the same resource and uses the same modifier as an uninterrupted
/// movement response.
pub(super) fn append_movement_condition_save_or_offer(
    events: &mut Vec<GameEvent>,
    context: MovementSaveContext<'_>,
    triggered: &ResolvedMovementCondition,
    condition_index: usize,
) -> Result<bool, String> {
    let MovementSaveContext {
        state,
        combat,
        target,
        ruleset,
        rng,
    } = context;
    let CombatTarget::AdditionalOpponent(attacker) = target else {
        append_movement_condition_save(events, state, combat, target, ruleset, rng, triggered)?;
        return Ok(false);
    };
    let Some(definition) = combat
        .setup
        .additional_opponents
        .iter()
        .find(|definition| definition.id == attacker)
    else {
        return Err("the moving opponent is not in the encounter roster".to_owned());
    };
    let can_offer = foresight_pool_size(state, ruleset).is_some()
        && !state.foresight_rolls.is_empty()
        && combat.foresight_used_round != Some(combat.round)
        && definition.targeting.visible
        && !player_has_condition_tag(combat, ruleset, crate::ConditionTag::Blinded)
        && !combat.area_blocks_sight_between(
            CombatTarget::Player,
            CombatTarget::AdditionalOpponent(attacker),
        );
    if !can_offer {
        append_movement_condition_save(events, state, combat, target, ruleset, rng, triggered)?;
        return Ok(false);
    }

    let dc = triggered
        .active
        .save_dc
        .map_or_else(|| spell_save_dc(state, ruleset), Ok)?;
    let (base_modifier, auto_failed) = target_saving_throw_state_with_conditions(
        state,
        ruleset,
        target,
        &triggered.trigger.ability,
        &combat.conditions,
    )?;
    let pending_penalty = pending_saving_throw_penalty(&combat.conditions, ruleset, target);
    let penalty_roll = pending_penalty
        .as_ref()
        .map(|(condition, sides)| {
            let title = ruleset
                .conditions
                .iter()
                .find(|definition| definition.id == *condition)
                .map_or(condition.as_str(), |definition| definition.title.as_str());
            roll_saving_throw_penalty(rng, &format!("{title}: saving throw penalty"), *sides)
                .map(Box::new)
        })
        .transpose()?;
    let penalty_total = penalty_roll.as_ref().map_or(0, |roll| roll.total);
    let modifier = base_modifier
        .checked_sub(penalty_total)
        .ok_or_else(|| "saving throw penalty exceeds the supported modifier".to_owned())?;
    let mode = condition_spell_save_mode(
        state,
        &combat.conditions,
        ruleset,
        &triggered.active,
        &triggered.trigger.ability,
        true,
    );
    if let Some(penalty) = penalty_roll.as_deref() {
        events.push(GameEvent::DiceRolled {
            roll: Box::new(penalty.clone()),
        });
    }
    events.push(
        GameEvent::CombatAdditionalOpponentConditionForesightOffered {
            pending: Box::new(crate::PendingAdditionalOpponentConditionForesight {
                attacker,
                condition: triggered.active.condition.clone(),
                condition_index,
                ability: triggered.trigger.ability.clone(),
                dc,
                timing: crate::ConditionSaveTiming::EndOfTurn,
                movement_trigger: Some(triggered.trigger.clone()),
                modifier,
                mode,
                auto_failed,
                penalty_condition: pending_penalty
                    .as_ref()
                    .map(|(condition, _)| condition.clone()),
                penalty_roll,
            }),
        },
    );
    Ok(true)
}

pub(super) fn append_movement_condition_failure(
    events: &mut Vec<GameEvent>,
    state: &GameState,
    combat: &mut CombatState,
    target: CombatTarget,
    ruleset: &RulesetCatalog,
    rng: &mut ChaCha8Rng,
    triggered: &ResolvedMovementCondition,
) -> Result<(), String> {
    combat.conditions = project_condition_change(
        &combat.conditions,
        target,
        &triggered.trigger.condition_on_failure,
        Some(triggered.trigger.condition_rounds),
        None,
        crate::ConditionSaveTiming::EndOfTurn,
        None,
        None,
    );
    let damage_roll = roll_dice(
        rng,
        &DiceRollRequest {
            label: format!("{}: movement damage", triggered.title),
            dice: triggered.trigger.damage_on_failure.dice.clone(),
            modifier: 0,
            mode: crate::RollMode::Normal,
            drop_lowest: 0,
            drop_highest: 0,
            d20_floor: None,
        },
    )
    .ok_or_else(|| "the movement-triggered damage could not be rolled".to_owned())?;
    let damage_type = &triggered.trigger.damage_on_failure.damage_type;
    let defenses = spell_damage_adjustments(state, ruleset, target, damage_type, false);
    let rolled_damage = i32::from(damage_roll.total);
    let adjusted_damage = damage_after_typed_adjustments(
        rolled_damage,
        defenses.multiplier,
        false,
        defenses.resisted,
        defenses.immune,
    );
    let hit_points = target_hit_points(state, ruleset, target)?.0;
    let amount = adjusted_damage.min(hit_points.max(0));
    let remaining_hp = hit_points.saturating_sub(amount).max(0);
    events.push(GameEvent::DiceRolled {
        roll: Box::new(damage_roll),
    });
    let damage_event_index = events.len();
    let mut damage_state = state.clone();
    damage_state.combat = Some(combat.clone());
    append_combat_damage_event(
        events,
        &damage_state,
        ruleset,
        target,
        amount,
        remaining_hp,
        rng,
    )?;
    if let Some(GameEvent::CombatDamageApplied {
        damage_adjustment, ..
    }) = events.get_mut(damage_event_index)
    {
        *damage_adjustment = Some(Box::new(crate::CombatDamageAdjustment {
            damage_type: damage_type.clone(),
            rolled_damage,
            resisted: defenses.resisted,
            vulnerable: defenses.vulnerable,
            immune: defenses.immune,
        }));
    }
    match target {
        CombatTarget::Enemy => combat.enemy_hp = remaining_hp,
        CombatTarget::AdditionalOpponent(id) => {
            if let Some(opponent) = combat
                .additional_opponents
                .iter_mut()
                .find(|opponent| opponent.id == id)
            {
                opponent.hit_points = remaining_hp;
            }
        }
        CombatTarget::Player => {}
        CombatTarget::Ally(id) => {
            if let Some(ally) = combat.allies.iter_mut().find(|ally| ally.id == id) {
                ally.hit_points = remaining_hp;
            }
        }
    }
    Ok(())
}

pub(super) fn append_combat_damage_event(
    events: &mut Vec<GameEvent>,
    state: &GameState,
    ruleset: &RulesetCatalog,
    target: CombatTarget,
    amount: i32,
    remaining_hp: i32,
    rng: &mut ChaCha8Rng,
) -> Result<(), String> {
    let concentration_save =
        roll_concentration_save(state, ruleset, target, amount, remaining_hp, rng)?;
    let roll = concentration_save
        .as_ref()
        .map(|save| Box::new(save.roll.clone()));
    events.push(GameEvent::CombatDamageApplied {
        target,
        amount,
        remaining_hp,
        concentration_save,
        damage_adjustment: None,
    });
    if let Some(roll) = roll {
        events.push(GameEvent::DiceRolled { roll });
    }
    Ok(())
}

pub(super) fn append_enemy_basic_attack_damage_event(
    events: &mut Vec<GameEvent>,
    state: &GameState,
    ruleset: &RulesetCatalog,
    rolled_damage: i32,
    target: CombatTarget,
    current_hit_points: i32,
    rng: &mut ChaCha8Rng,
) -> Result<i32, String> {
    let damage_type = state.combat.as_ref().and_then(|combat| {
        combat
            .setup
            .enemy_basic_attack_damage_type
            .as_deref()
            .cloned()
    });
    let defenses = damage_type.as_ref().map_or(
        TypedDamageAdjustment {
            multiplier: 1,
            resisted: false,
            vulnerable: false,
            immune: false,
        },
        |damage_type| {
            typed_damage_adjustments(
                state,
                ruleset,
                target,
                damage_type,
                state
                    .combat
                    .as_ref()
                    .is_some_and(|combat| combat.setup.enemy_basic_attack_magical),
                false,
            )
        },
    );
    let damage_before_cap = damage_after_typed_adjustments(
        rolled_damage,
        defenses.multiplier,
        false,
        defenses.resisted,
        defenses.immune,
    );
    let amount = damage_before_cap.min(current_hit_points.max(0));
    let remaining_hp = current_hit_points.saturating_sub(amount).max(0);
    let damage_event_index = events.len();
    append_combat_damage_event(events, state, ruleset, target, amount, remaining_hp, rng)?;
    if let Some(GameEvent::CombatDamageApplied {
        damage_adjustment, ..
    }) = events.get_mut(damage_event_index)
        && let Some(damage_type) = damage_type
    {
        *damage_adjustment = Some(Box::new(crate::CombatDamageAdjustment {
            damage_type,
            rolled_damage,
            resisted: defenses.resisted,
            vulnerable: defenses.vulnerable,
            immune: defenses.immune,
        }));
    }
    Ok(remaining_hp)
}

pub(super) fn append_enemy_attack_roll(
    mut events: Vec<GameEvent>,
    state: &GameState,
    combat: &CombatState,
    turn_combat: &CombatState,
    player_ac: i16,
    ruleset_catalog: &RulesetCatalog,
    rng: &mut ChaCha8Rng,
) -> Result<(Vec<GameEvent>, Option<EnemyAttackRoll>), String> {
    let target = turn_combat.enemy_attack_target();
    let mode = combat_attack_roll_mode(
        state,
        Some(turn_combat),
        CombatTarget::Enemy,
        target,
        ruleset_catalog,
    );
    let attack_modifier = apply_exhaustion_d20_penalty(
        i16::from(
            turn_combat
                .active_boss_phase()
                .and_then(|phase| phase.attack_bonus)
                .unwrap_or(combat.setup.enemy_attack_bonus),
        ),
        exhaustion_effects_for_target(state, ruleset_catalog, CombatTarget::Enemy),
    )?;
    let target_ac = match target {
        CombatTarget::Player => u8::try_from(player_ac.max(0)).unwrap_or_default(),
        CombatTarget::Ally(id) => {
            let Some(ally) = combat
                .setup
                .battlefield
                .as_ref()
                .and_then(|field| field.allies.iter().find(|ally| ally.id == id))
            else {
                return Err("the primary opponent's ally target is not in the encounter".to_owned());
            };
            super::duel_armor_class(ally.armor_class, turn_combat, ruleset_catalog, target)?
        }
        CombatTarget::Enemy | CombatTarget::AdditionalOpponent(_) => {
            return Err("the primary opponent has an invalid basic attack target".to_owned());
        }
    };
    if protection_reaction_available(state, turn_combat, target, ruleset_catalog) {
        events.push(GameEvent::CombatProtectionReactionOffered {
            pending: Box::new(crate::PendingProtectionAttack {
                target,
                attack_modifier,
                attack_mode: mode,
                target_ac,
            }),
        });
        return Ok((events, None));
    }
    let attack = roll_attack_with_mode(
        rng,
        &format!("{} attack", combat.setup.enemy_name),
        attack_modifier,
        mode,
    )
    .ok_or_else(|| "the enemy attack dice could not be rolled".to_owned())?;
    let hit = attack_hits(&attack, target_ac);
    events.push(GameEvent::DiceRolled {
        roll: Box::new(attack.clone()),
    });
    if !hit {
        events.push(GameEvent::CombatAttackResolved {
            attacker: CombatActor::Enemy,
            target: Some(target),
            total: attack.total,
            target_ac,
            hit: false,
        });
        return Ok((events, None));
    }
    Ok((
        events,
        Some(EnemyAttackRoll {
            roll: attack,
            target_ac,
            target,
        }),
    ))
}
