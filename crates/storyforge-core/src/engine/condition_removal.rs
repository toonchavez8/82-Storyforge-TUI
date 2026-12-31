//! Resolve condition removal and movement triggers.

use super::{
    ChaCha8Rng, CombatActor, CombatState, CombatTarget, ContentId, DuelDistanceChange, GameEvent,
    GameState, ResolvedMovementCondition, RulesetCatalog, combat_ai, condition_escape_event,
    condition_has_tag, condition_prevents_actions, enemy_duel_move,
};

pub(super) fn condition_action_removal_event(
    combat: &CombatState,
    ruleset_catalog: &RulesetCatalog,
    target: CombatTarget,
    selected_condition: Option<&ContentId>,
) -> Option<GameEvent> {
    condition_removal_event(
        combat,
        ruleset_catalog,
        target,
        selected_condition,
        crate::ConditionTag::ActionRemovable,
    )
}

pub(super) fn condition_removal_event(
    combat: &CombatState,
    ruleset_catalog: &RulesetCatalog,
    target: CombatTarget,
    selected_condition: Option<&ContentId>,
    tag: crate::ConditionTag,
) -> Option<GameEvent> {
    if condition_prevents_actions(combat, target, ruleset_catalog) {
        return None;
    }
    let (index, condition, condition_title) =
        combat
            .conditions
            .iter()
            .enumerate()
            .find_map(|(index, active)| {
                if active.target != target
                    || active.rounds_remaining == 0
                    || selected_condition.is_some_and(|selected| selected != &active.condition)
                {
                    return None;
                }
                let definition = ruleset_catalog
                    .conditions
                    .iter()
                    .find(|definition| definition.id == active.condition)?;
                (definition.tags.contains(&tag)
                    && (target == CombatTarget::Enemy
                        || definition.action_escape_ability.is_none()))
                .then(|| (index, active.condition.clone(), definition.title.clone()))
            })?;
    let mut remaining_conditions = combat.conditions.clone();
    remaining_conditions.remove(index);
    Some(GameEvent::CombatConditionRemovedByAction {
        target,
        condition,
        condition_title,
        previous_conditions: combat.conditions.clone(),
        remaining_conditions,
    })
}

pub(super) fn action_removable_conditions(
    combat: &CombatState,
    ruleset_catalog: &RulesetCatalog,
    target: CombatTarget,
) -> Vec<ContentId> {
    removable_conditions(
        combat,
        ruleset_catalog,
        target,
        crate::ConditionTag::ActionRemovable,
    )
}

pub(super) fn condition_is_removable(ruleset: &RulesetCatalog, condition: &ContentId) -> bool {
    condition_has_tag(ruleset, condition, crate::ConditionTag::ActionRemovable)
        || condition_has_tag(
            ruleset,
            condition,
            crate::ConditionTag::BonusActionRemovable,
        )
}

pub(super) fn bonus_condition_removal_event(
    combat: &CombatState,
    ruleset: &RulesetCatalog,
    index: u16,
) -> Option<GameEvent> {
    if combat.bonus_action_used
        || combat.pending_enemy_attack.is_some()
        || combat.pending_enemy_spell.is_some()
        || combat.pending_condition_resistance.is_some()
    {
        return None;
    }
    let available = removable_conditions(
        combat,
        ruleset,
        CombatTarget::Player,
        crate::ConditionTag::BonusActionRemovable,
    );
    let condition = available.get(usize::from(index))?;
    condition_removal_event(
        combat,
        ruleset,
        CombatTarget::Player,
        Some(condition),
        crate::ConditionTag::BonusActionRemovable,
    )
}

pub(super) fn removable_conditions(
    combat: &CombatState,
    ruleset_catalog: &RulesetCatalog,
    target: CombatTarget,
    tag: crate::ConditionTag,
) -> Vec<ContentId> {
    if combat.outcome.is_some() || condition_prevents_actions(combat, target, ruleset_catalog) {
        return Vec::new();
    }
    let mut conditions = Vec::new();
    for active in &combat.conditions {
        if active.target != target || active.rounds_remaining == 0 {
            continue;
        }
        let Some(definition) = ruleset_catalog
            .conditions
            .iter()
            .find(|definition| definition.id == active.condition)
        else {
            continue;
        };
        if !definition.tags.contains(&tag)
            || definition.action_escape_ability.is_some()
            || conditions.contains(&active.condition)
        {
            continue;
        }
        conditions.push(active.condition.clone());
    }
    conditions
}

pub(super) fn append_enemy_movement(
    events: &mut Vec<GameEvent>,
    state: &GameState,
    combat: &mut CombatState,
    ruleset: &RulesetCatalog,
    rng: &mut ChaCha8Rng,
) -> Result<bool, String> {
    if combat_ai::controls_zone_movement(events, state, combat) {
        return Ok(false);
    }
    let Some(change) = enemy_duel_move(state, combat, ruleset) else {
        return Ok(false);
    };
    apply_enemy_movement(events, combat, change);
    append_movement_condition_saves(events, state, combat, CombatTarget::Enemy, ruleset, rng)?;
    Ok(combat.enemy_hp <= 0)
}

pub(super) fn apply_enemy_movement(
    events: &mut Vec<GameEvent>,
    combat: &mut CombatState,
    change: DuelDistanceChange,
) {
    let Some(opponent) = combat.setup.opponent.as_mut() else {
        return;
    };
    opponent.distance_feet = change.current;
    if let Some(field) = combat.battlefield.as_mut() {
        field.duel_moved(CombatActor::Enemy, change.previous, change.current);
    }
    events.push(change.event(CombatActor::Enemy));
}

pub(super) fn append_enemy_escape(
    events: &mut Vec<GameEvent>,
    state: &GameState,
    combat: &CombatState,
    ruleset: &RulesetCatalog,
    rng: &mut ChaCha8Rng,
) -> Result<bool, String> {
    if condition_prevents_actions(combat, CombatTarget::Enemy, ruleset) {
        return Ok(false);
    }
    let Some(event) = condition_escape_event(state, combat, ruleset, rng)? else {
        return Ok(false);
    };
    let rolls = match &event {
        GameEvent::CombatConditionEscapeResolved { check, .. } => vec![check.clone()],
        GameEvent::GrappleEscapeContestResolved {
            opponent_check,
            player_check,
            ..
        } => vec![opponent_check.clone(), player_check.clone()],
        _ => return Ok(false),
    };
    events.push(event);
    events.extend(rolls.into_iter().map(|roll| GameEvent::DiceRolled { roll }));
    Ok(true)
}

pub(super) fn append_movement_condition_saves(
    events: &mut Vec<GameEvent>,
    state: &GameState,
    combat: &mut CombatState,
    target: CombatTarget,
    ruleset: &RulesetCatalog,
    rng: &mut ChaCha8Rng,
) -> Result<(), String> {
    append_movement_condition_saves_from_index(events, state, combat, target, ruleset, rng, 0)?;
    Ok(())
}

/// Resolves movement-triggered saves from the supplied active-condition cursor.
///
/// Added-opponent saves may pause before the d20. The cursor keeps a resumed
/// movement from repeating saves already resolved earlier in the same move.
pub(super) fn append_movement_condition_saves_from_index(
    events: &mut Vec<GameEvent>,
    state: &GameState,
    combat: &mut CombatState,
    target: CombatTarget,
    ruleset: &RulesetCatalog,
    rng: &mut ChaCha8Rng,
    start_index: usize,
) -> Result<bool, String> {
    let triggered_conditions: Vec<_> = combat
        .conditions
        .iter()
        .enumerate()
        .filter(|(_, active)| active.target == target && active.rounds_remaining > 0)
        .filter_map(|(index, active)| {
            ruleset
                .conditions
                .iter()
                .find(|definition| definition.id == active.condition)
                .and_then(|definition| {
                    definition.movement_trigger.as_ref().map(|trigger| {
                        (
                            index,
                            ResolvedMovementCondition {
                                active: active.clone(),
                                title: definition.title.clone(),
                                trigger: trigger.clone(),
                            },
                        )
                    })
                })
        })
        .collect();
    for (condition_index, triggered) in triggered_conditions
        .into_iter()
        .filter(|(index, _)| *index >= start_index)
    {
        if super::append_movement_condition_save_or_offer(
            events,
            super::MovementSaveContext {
                state,
                combat,
                target,
                ruleset,
                rng,
            },
            &triggered,
            condition_index,
        )? {
            return Ok(true);
        }
    }
    Ok(false)
}
