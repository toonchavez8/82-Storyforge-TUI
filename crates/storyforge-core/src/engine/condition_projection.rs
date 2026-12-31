//! Validate and project condition turns and events.

use super::{
    ChaCha8Rng, CombatCondition, CombatOutcome, CombatState, CombatTarget, ConditionSaveSchedule,
    DiceRollRequest, GameEvent, GameState, RulesetCatalog, SpellEffectApplication, ability_name,
    append_combat_damage_event, append_combat_end, append_condition_saves,
    condition_spell_save_mode, foresight_pool_size, mark_saving_throw_penalty_spent,
    pending_saving_throw_penalty, player_has_condition_tag, roll_attack_with_mode, roll_dice,
    roll_saving_throw_penalty, target_hit_points, target_saving_throw_state_with_conditions,
};

pub(super) fn append_condition_saves_with_limit(
    events: Vec<GameEvent>,
    state: &GameState,
    conditions: Vec<CombatCondition>,
    schedule: ConditionSaveSchedule,
    ruleset_catalog: &RulesetCatalog,
    rng: &mut ChaCha8Rng,
) -> Result<Vec<GameEvent>, String> {
    append_condition_saves_from_index(events, state, conditions, schedule, ruleset_catalog, rng, 0)
}

pub(super) fn append_condition_saves_from_index(
    mut events: Vec<GameEvent>,
    state: &GameState,
    mut conditions: Vec<CombatCondition>,
    schedule: ConditionSaveSchedule,
    ruleset_catalog: &RulesetCatalog,
    rng: &mut ChaCha8Rng,
    start_index: usize,
) -> Result<Vec<GameEvent>, String> {
    let ConditionSaveSchedule {
        target,
        timing,
        max_saves,
    } = schedule;
    let mut saves_resolved = 0;
    for index in start_index..conditions.len() {
        let progress = append_scheduled_condition_save(
            &mut events,
            state,
            &mut conditions,
            ConditionSaveSchedule {
                target,
                timing,
                max_saves: None,
            },
            ruleset_catalog,
            rng,
            index,
        )?;
        match progress {
            ScheduledConditionSave::Skipped => {}
            ScheduledConditionSave::Paused => return Ok(events),
            ScheduledConditionSave::Resolved => {
                saves_resolved += 1;
                if max_saves.is_some_and(|limit| saves_resolved >= limit) {
                    break;
                }
            }
        }
    }
    Ok(events)
}

enum ScheduledConditionSave {
    Skipped,
    Paused,
    Resolved,
}

fn append_scheduled_condition_save(
    events: &mut Vec<GameEvent>,
    state: &GameState,
    conditions: &mut [CombatCondition],
    schedule: ConditionSaveSchedule,
    ruleset_catalog: &RulesetCatalog,
    rng: &mut ChaCha8Rng,
    index: usize,
) -> Result<ScheduledConditionSave, String> {
    let ConditionSaveSchedule { target, timing, .. } = schedule;
    let active = &conditions[index];
    let Some(ability) = active.ends_on_save.as_ref().filter(|_| {
        active.target == target && active.rounds_remaining > 0 && active.save_timing == timing
    }) else {
        return Ok(ScheduledConditionSave::Skipped);
    };
    let dc = active
        .save_dc
        .ok_or_else(|| "a save-ended condition is missing its save DC".to_owned())?;
    let (base_modifier, auto_failed) = target_saving_throw_state_with_conditions(
        state,
        ruleset_catalog,
        target,
        ability,
        conditions,
    )?;
    let pending_penalty = pending_saving_throw_penalty(conditions, ruleset_catalog, target);
    let penalty_roll = roll_condition_save_penalty(pending_penalty.as_ref(), ruleset_catalog, rng)?;
    let penalty_total = penalty_roll.as_ref().map_or(0, |roll| roll.total);
    let modifier = base_modifier
        .checked_sub(penalty_total)
        .ok_or_else(|| "saving throw penalty exceeds the supported modifier".to_owned())?;
    let mode =
        condition_spell_save_mode(state, conditions, ruleset_catalog, active, ability, false);
    if let Some(attacker) =
        additional_opponent_save_foresight_target(state, conditions, target, ruleset_catalog)
    {
        if let Some(penalty) = penalty_roll.as_deref() {
            events.push(GameEvent::DiceRolled {
                roll: Box::new(penalty.clone()),
            });
        }
        events.push(
            GameEvent::CombatAdditionalOpponentConditionForesightOffered {
                pending: Box::new(crate::PendingAdditionalOpponentConditionForesight {
                    attacker,
                    condition: active.condition.clone(),
                    condition_index: index,
                    ability: ability.clone(),
                    dc,
                    timing,
                    movement_trigger: None,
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
        return Ok(ScheduledConditionSave::Paused);
    }
    let condition_name = ruleset_catalog
        .conditions
        .iter()
        .find(|definition| definition.id == active.condition)
        .map_or(active.condition.as_str(), |definition| {
            definition.title.as_str()
        });
    let ability_name = ability_name(ruleset_catalog, ability);
    let roll = roll_attack_with_mode(
        rng,
        &format!(
            "{condition_name}: {ability_name} save {}",
            match timing {
                crate::ConditionSaveTiming::StartOfTurn => "at start of turn",
                crate::ConditionSaveTiming::EndOfTurn => "at end of turn",
                crate::ConditionSaveTiming::SpendAction => "by spending an action",
            }
        ),
        modifier,
        mode,
    )
    .ok_or_else(|| "the condition ending save could not be rolled".to_owned())?;
    let success = !auto_failed && roll.total >= i16::from(dc);
    events.push(GameEvent::DiceRolled {
        roll: Box::new(roll.clone()),
    });
    events.push(GameEvent::CombatConditionSaveResolved {
        target,
        condition: active.condition.clone(),
        roll: Box::new(roll),
        dc,
        timing,
        penalty_condition: pending_penalty
            .as_ref()
            .map(|(condition, _)| condition.clone()),
        penalty_roll,
        success,
    });
    if let Some((condition, _)) = pending_penalty {
        mark_saving_throw_penalty_spent(conditions, target, &condition);
    }
    if success {
        // Later saves in this turn see the same removals as the event reducer.
        conditions[index].rounds_remaining = 0;
    }
    Ok(ScheduledConditionSave::Resolved)
}

fn roll_condition_save_penalty(
    pending: Option<&(crate::ContentId, u8)>,
    ruleset_catalog: &RulesetCatalog,
    rng: &mut ChaCha8Rng,
) -> Result<Option<Box<crate::DiceRoll>>, String> {
    pending
        .map(|(condition, sides)| {
            let title = ruleset_catalog
                .conditions
                .iter()
                .find(|definition| definition.id == *condition)
                .map_or(condition.as_str(), |definition| definition.title.as_str());
            roll_saving_throw_penalty(rng, &format!("{title}: saving throw penalty"), *sides)
                .map(Box::new)
        })
        .transpose()
}

fn additional_opponent_save_foresight_target(
    state: &GameState,
    conditions: &[CombatCondition],
    target: CombatTarget,
    ruleset_catalog: &RulesetCatalog,
) -> Option<crate::OpponentId> {
    let CombatTarget::AdditionalOpponent(attacker) = target else {
        return None;
    };
    let combat = state.combat.as_ref()?;
    let opponent = combat
        .setup
        .additional_opponents
        .iter()
        .find(|opponent| opponent.id == attacker)?;
    (foresight_pool_size(state, ruleset_catalog).is_some()
        && !state.foresight_rolls.is_empty()
        && combat.foresight_used_round != Some(combat.round)
        && opponent.targeting.visible
        && !player_has_condition_tag(combat, ruleset_catalog, crate::ConditionTag::Blinded)
        && !combat.area_blocks_sight_between(
            CombatTarget::Player,
            CombatTarget::AdditionalOpponent(attacker),
        )
        && conditions
            .iter()
            .any(|condition| condition.target == target && condition.rounds_remaining > 0))
    .then_some(attacker)
}

pub(super) fn append_condition_action_save(
    events: Vec<GameEvent>,
    state: &GameState,
    combat: &CombatState,
    target: CombatTarget,
    ruleset_catalog: &RulesetCatalog,
    rng: &mut ChaCha8Rng,
) -> Result<(Vec<GameEvent>, bool), String> {
    let conditions = project_conditions_from_events(&events, target, combat.conditions.clone());
    let has_action_save = conditions.iter().any(|condition| {
        condition.target == target
            && condition.rounds_remaining > 0
            && condition.ends_on_save.is_some()
            && condition.save_timing == crate::ConditionSaveTiming::SpendAction
    });
    if !has_action_save {
        return Ok((events, false));
    }

    let events = append_condition_saves_with_limit(
        events,
        state,
        conditions,
        ConditionSaveSchedule {
            target,
            timing: crate::ConditionSaveTiming::SpendAction,
            max_saves: Some(1),
        },
        ruleset_catalog,
        rng,
    )?;
    Ok((events, true))
}

pub(super) fn append_condition_turn_end(
    events: Vec<GameEvent>,
    state: &GameState,
    combat: &CombatState,
    target: CombatTarget,
    ruleset_catalog: &RulesetCatalog,
    rng: &mut ChaCha8Rng,
) -> Result<(Vec<GameEvent>, bool), String> {
    let conditions = project_conditions_from_events(&events, target, combat.conditions.clone());
    let events = append_condition_saves(
        events,
        state,
        conditions,
        target,
        crate::ConditionSaveTiming::EndOfTurn,
        ruleset_catalog,
        rng,
    )?;
    append_condition_end_damage(events, state, combat, target, ruleset_catalog, rng)
}

pub(super) fn append_condition_end_damage(
    mut events: Vec<GameEvent>,
    state: &GameState,
    combat: &CombatState,
    target: CombatTarget,
    ruleset_catalog: &RulesetCatalog,
    rng: &mut ChaCha8Rng,
) -> Result<(Vec<GameEvent>, bool), String> {
    let mut hit_points = target_hit_points(state, ruleset_catalog, target)?.0;
    for event in &events {
        match event {
            GameEvent::CombatDamageApplied {
                target: damaged_target,
                remaining_hp,
                ..
            } if *damaged_target == target => hit_points = *remaining_hp,
            GameEvent::CombatPlayerHealed { hp } if target == CombatTarget::Player => {
                hit_points = *hp;
            }
            _ => {}
        }
    }
    let conditions = project_conditions_from_events(&events, target, combat.conditions.clone());
    let pending_conditions = conditions
        .iter()
        .filter(|active| active.target == target && active.rounds_remaining > 0)
        .filter_map(|active| {
            active
                .pending_damage
                .clone()
                .map(|pending| (active.condition.clone(), pending))
        })
        .collect::<Vec<_>>();
    for (condition, pending) in pending_conditions {
        let condition_name = ruleset_catalog
            .conditions
            .iter()
            .find(|definition| definition.id == condition)
            .map_or_else(
                || condition.to_string(),
                |definition| definition.title.clone(),
            );
        let roll = roll_dice(
            rng,
            &DiceRollRequest {
                label: format!("{condition_name}: next-turn damage"),
                dice: pending.damage.dice.clone(),
                modifier: 0,
                mode: crate::RollMode::Normal,
                drop_lowest: 0,
                drop_highest: 0,
                d20_floor: None,
            },
        )
        .ok_or_else(|| "the condition's delayed damage could not be rolled".to_owned())?;
        let rolled_damage = i32::from(roll.total.max(0));
        let rolled_damage = if pending.half_damage {
            rolled_damage / 2
        } else {
            rolled_damage
        };
        let amount = rolled_damage.min(hit_points.max(0));
        hit_points = hit_points.saturating_sub(amount).max(0);
        events.push(GameEvent::DiceRolled {
            roll: Box::new(roll),
        });
        append_combat_damage_event(
            &mut events,
            state,
            ruleset_catalog,
            target,
            amount,
            hit_points,
            rng,
        )?;
        if hit_points == 0 {
            let outcome = match target {
                CombatTarget::Enemy => Some(CombatOutcome::Victory),
                CombatTarget::Player => Some(CombatOutcome::Defeat),
                // An added opponent can be defeated without ending the duel.
                CombatTarget::AdditionalOpponent(_) | CombatTarget::Ally(_) => None,
            };
            return Ok(match outcome {
                Some(outcome) => (append_combat_end(events, combat, outcome, state), true),
                None => (events, false),
            });
        }
    }
    Ok((events, false))
}

pub(super) fn project_conditions_from_events(
    events: &[GameEvent],
    target: CombatTarget,
    mut conditions: Vec<CombatCondition>,
) -> Vec<CombatCondition> {
    for event in events {
        match event {
            GameEvent::TargetedSpellCast(cast) => {
                for application in &cast.applications {
                    project_saving_throw_penalty_consumption(
                        &mut conditions,
                        cast.target,
                        application,
                    );
                }
            }
            GameEvent::CombatDamageApplied {
                concentration_save: Some(save),
                ..
            } if !save.success => {
                conditions.retain(|active| active.source_spell.as_ref() != Some(&save.spell));
            }
            GameEvent::CombatConditionSaveResolved {
                target: saved_target,
                condition,
                success: true,
                ..
            } if *saved_target == target => {
                conditions
                    .retain(|active| active.target != target || active.condition != *condition);
            }
            GameEvent::CombatConditionSaveResolved {
                target: saved_target,
                penalty_condition: Some(condition),
                ..
            }
            | GameEvent::CombatConditionMovementSaveResolved {
                target: saved_target,
                penalty_condition: Some(condition),
                ..
            } if *saved_target == target => {
                mark_saving_throw_penalty_spent(&mut conditions, target, condition);
            }
            GameEvent::CombatGrappleResolved {
                previous_conditions,
                current_conditions,
                ..
            }
            | GameEvent::CombatConditionResisted {
                previous_conditions,
                current_conditions,
                ..
            } if conditions == *previous_conditions => conditions.clone_from(current_conditions),
            GameEvent::CombatConditionEscapeResolved {
                condition,
                success: true,
                ..
            }
            | GameEvent::GrappleEscapeContestResolved {
                condition,
                success: true,
                ..
            } => conditions.retain(|active| {
                active.target != CombatTarget::Enemy || active.condition != *condition
            }),
            GameEvent::CombatConditionRemovedByAction {
                target: removed_target,
                condition,
                ..
            } if *removed_target == target => {
                conditions
                    .retain(|active| active.target != target || active.condition != *condition);
            }
            GameEvent::CombatBossConditionCleared { condition, .. } => {
                conditions.retain(|active| {
                    active.target != CombatTarget::Enemy || active.condition != *condition
                });
            }
            GameEvent::CombatBossConditionApplied { condition, .. }
            | GameEvent::CombatWeaponMasterySapApplied { condition, .. }
            | GameEvent::CombatWeaponMasterySlowApplied { condition, .. }
            | GameEvent::CombatWeaponMasteryVexApplied { condition, .. }
                if condition.target == target =>
            {
                conditions.retain(|active| {
                    active.target != target || active.condition != condition.condition
                });
                conditions.push(condition.clone());
            }
            GameEvent::CombatWeaponMasteryToppleResolved {
                condition: Some(condition),
                ..
            } if condition.target == target => {
                project_condition_snapshot(&mut conditions, target, condition);
            }
            _ => {}
        }
    }
    conditions
}

fn project_condition_snapshot(
    conditions: &mut Vec<CombatCondition>,
    target: CombatTarget,
    condition: &CombatCondition,
) {
    conditions.retain(|active| active.target != target || active.condition != condition.condition);
    conditions.push(condition.clone());
}

pub(super) fn project_saving_throw_penalty_consumption(
    conditions: &mut [CombatCondition],
    target: CombatTarget,
    application: &SpellEffectApplication,
) {
    match application {
        SpellEffectApplication::SavingThrow {
            penalty_condition: Some(condition),
            penalty_roll: Some(_),
            effects,
            ..
        } => {
            mark_saving_throw_penalty_spent(conditions, target, condition);
            for effect in effects {
                project_saving_throw_penalty_consumption(conditions, target, effect);
            }
        }
        SpellEffectApplication::SavingThrow { effects, .. }
        | SpellEffectApplication::SavingThrowAutomaticallySucceeded { effects, .. }
        | SpellEffectApplication::RangedSpellAttack {
            on_hit: effects, ..
        } => {
            for effect in effects {
                project_saving_throw_penalty_consumption(conditions, target, effect);
            }
        }
        SpellEffectApplication::Area { targets, .. } => {
            for target in targets {
                for effect in &target.effects {
                    project_saving_throw_penalty_consumption(conditions, target.target, effect);
                }
            }
        }
        _ => {}
    }
}

pub(super) fn append_condition_turn_start(
    events: Vec<GameEvent>,
    state: &GameState,
    combat: &CombatState,
    target: CombatTarget,
    ruleset_catalog: &RulesetCatalog,
    rng: &mut ChaCha8Rng,
) -> Result<(Vec<GameEvent>, CombatState), String> {
    let conditions = project_conditions_from_events(&events, target, combat.conditions.clone());
    let events = append_condition_saves(
        events,
        state,
        conditions,
        target,
        crate::ConditionSaveTiming::StartOfTurn,
        ruleset_catalog,
        rng,
    )?;
    let mut turn_combat = combat.clone();
    turn_combat.conditions =
        project_conditions_from_events(&events, target, combat.conditions.clone());
    Ok((events, turn_combat))
}
