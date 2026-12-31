//! Replay validation for persisted Foresight combat choices.

use super::super::{can_observe_duel_opponent, player_has_condition_tag};
use super::{
    CombatAction, CombatActor, CombatTarget, DiceGroup, DiceRoll, DiceRollRequest, GameCommand,
    GameEvent, GameState, RulesetCatalog, RuntimeRules,
    apply_events_with_magic_rules_and_shop_locations, foresight_pool_size, handle_command_with_rng,
    matches_roll, rng_from_state,
};

/// Applies a stored d20 only when the adjacent authored events prove its use.
pub fn apply(state: &mut GameState, events: &[GameEvent], index: usize, ruleset: &RulesetCatalog) {
    let Some(GameEvent::ForesightCombatRollUsed {
        index: pool_index,
        roll,
    }) = events.get(index)
    else {
        return;
    };
    let [die] = roll.dice.as_slice() else {
        return;
    };
    let additional_opponent_attack =
        valid_additional_opponent_attack(state, events, index, *pool_index, roll, ruleset);
    let additional_opponent_condition_save =
        valid_additional_opponent_condition_save(state, events, index, *pool_index, roll, ruleset);
    let valid = foresight_pool_size(state, ruleset).is_some()
        && state.foresight_rolls.get(*pool_index) == Some(&die.value)
        && matches_roll(roll, &roll.request)
        && events[..index].iter().any(|event| {
            matches!(event, GameEvent::CombatActionDeclared { action }
                if action.supports_foresight_attack() || action.supports_foresight_check() || action.supports_opponent_foresight())
                || matches!(event, GameEvent::ForesightAdditionalOpponentAttackChosen { .. })
                || matches!(event, GameEvent::ForesightAdditionalOpponentConditionSaveChosen { .. })
        })
        && (matches!(events.get(index + 1), Some(GameEvent::CombatAttackResolved {
            attacker: CombatActor::Player, total, ..
        }) if *total == roll.total)
            || valid_contest_check(events, index, roll)
            || matches!(events.get(index + 1), Some(GameEvent::CombatEscapeResolved { total, .. })
                if *total == roll.total && roll.request.label == "Escape check")
            || matches!(events.get(index + 1), Some(GameEvent::CombatStabilizationCheckResolved { total, .. })
                if *total == roll.total && roll.request.label.ends_with(" stabilization check"))
            || matches!(events.get(index + 1), Some(GameEvent::CombatIntimidationResolved { .. })
                if roll.request.label == "Combat intimidation")
            || valid_opponent_check(state, events, index, roll, ruleset)
            || additional_opponent_attack
            || additional_opponent_condition_save)
        && state
            .combat
            .as_ref()
            .is_some_and(|combat| combat.foresight_used_round != Some(combat.round));
    if valid {
        state.foresight_rolls.remove(*pool_index);
        if let Some(combat) = state.combat.as_mut() {
            combat.foresight_used_round = Some(combat.round);
        }
    }
}

fn valid_additional_opponent_condition_save(
    state: &GameState,
    events: &[GameEvent],
    index: usize,
    pool_index: usize,
    roll: &DiceRoll,
    ruleset: &RulesetCatalog,
) -> bool {
    let Some(GameEvent::ForesightAdditionalOpponentConditionSaveChosen {
        attacker,
        roll_index,
    }) = index.checked_sub(1).and_then(|prior| events.get(prior))
    else {
        return false;
    };
    let Some(combat) = state.combat.as_ref() else {
        return false;
    };
    let Some(pending) = combat
        .pending_additional_opponent_condition_foresight
        .as_ref()
        .filter(|pending| pending.attacker == *attacker)
    else {
        return false;
    };
    let Some(opponent) = combat
        .setup
        .additional_opponents
        .iter()
        .find(|opponent| opponent.id == *attacker)
    else {
        return false;
    };
    if pending.movement_trigger.is_some() {
        return valid_additional_opponent_movement_condition_save(
            state, events, index, pool_index, roll, ruleset,
        );
    }
    let timing = pending.timing;
    let Some(GameEvent::CombatConditionSaveResolved {
        target,
        condition,
        roll: resolved,
        dc,
        timing: resolved_timing,
        penalty_condition,
        penalty_roll,
        success,
    }) = events.get(index + 1)
    else {
        return false;
    };
    let condition_name = ruleset
        .conditions
        .iter()
        .find(|condition| condition.id == pending.condition)
        .map_or(pending.condition.as_str(), |condition| {
            condition.title.as_str()
        });
    let ability_name = ruleset
        .abilities
        .iter()
        .find(|ability| ability.id == pending.ability)
        .map_or(pending.ability.as_str(), |ability| ability.title.as_str());
    let timing_label = match timing {
        crate::ConditionSaveTiming::StartOfTurn => "at start of turn",
        crate::ConditionSaveTiming::EndOfTurn => "at end of turn",
        crate::ConditionSaveTiming::SpendAction => "by spending an action",
    };
    let expected = DiceRollRequest {
        label: format!("{condition_name}: {ability_name} save {timing_label}"),
        dice: vec![DiceGroup {
            count: 1,
            sides: 20,
        }],
        modifier: pending.modifier,
        mode: crate::RollMode::Normal,
        drop_lowest: 0,
        drop_highest: 0,
        d20_floor: None,
    };
    *roll_index == pool_index
        && opponent.targeting.visible
        && !player_has_condition_tag(combat, ruleset, crate::ConditionTag::Blinded)
        && !combat.area_blocks_sight_between(
            CombatTarget::Player,
            CombatTarget::AdditionalOpponent(*attacker),
        )
        && combat.foresight_used_round != Some(combat.round)
        && matches_roll(roll, &expected)
        && *target == CombatTarget::AdditionalOpponent(*attacker)
        && *condition == pending.condition
        && *dc == pending.dc
        && *resolved_timing == timing
        && pending.movement_trigger.is_none()
        && resolved.as_ref() == roll
        && *penalty_condition == pending.penalty_condition
        && penalty_roll.as_ref() == pending.penalty_roll.as_ref()
        && *success == (!pending.auto_failed && roll.total >= i16::from(pending.dc))
}

fn valid_additional_opponent_movement_condition_save(
    state: &GameState,
    events: &[GameEvent],
    index: usize,
    pool_index: usize,
    roll: &DiceRoll,
    ruleset: &RulesetCatalog,
) -> bool {
    let Some(GameEvent::ForesightAdditionalOpponentConditionSaveChosen {
        attacker,
        roll_index: selected_roll_index,
    }) = index.checked_sub(1).and_then(|prior| events.get(prior))
    else {
        return false;
    };
    let Some(combat) = state.combat.as_ref() else {
        return false;
    };
    let Some(pending) = combat
        .pending_additional_opponent_condition_foresight
        .as_ref()
        .filter(|pending| pending.attacker == *attacker)
    else {
        return false;
    };
    let Some(opponent) = combat
        .setup
        .additional_opponents
        .iter()
        .find(|opponent| opponent.id == *attacker)
    else {
        return false;
    };
    let Some(trigger) = pending.movement_trigger.as_ref() else {
        return false;
    };
    let Some(condition_definition) = ruleset
        .conditions
        .iter()
        .find(|condition| condition.id == pending.condition)
    else {
        return false;
    };
    if condition_definition.movement_trigger.as_ref() != Some(trigger) {
        return false;
    }
    let ability_name = ruleset
        .abilities
        .iter()
        .find(|ability| ability.id == pending.ability)
        .map_or(pending.ability.as_str(), |ability| ability.title.as_str());
    let Some(GameEvent::CombatConditionMovementSaveResolved {
        target,
        condition: saved_condition,
        roll: resolved,
        dc,
        penalty_condition,
        penalty_roll,
        success,
    }) = events.get(index + 1)
    else {
        return false;
    };
    let expected = DiceRollRequest {
        label: format!(
            "{}: {ability_name} movement save",
            condition_definition.title
        ),
        dice: vec![DiceGroup {
            count: 1,
            sides: 20,
        }],
        modifier: pending.modifier,
        mode: crate::RollMode::Normal,
        drop_lowest: 0,
        drop_highest: 0,
        d20_floor: None,
    };
    *selected_roll_index == pool_index
        && opponent.targeting.visible
        && !player_has_condition_tag(combat, ruleset, crate::ConditionTag::Blinded)
        && !combat.area_blocks_sight_between(
            CombatTarget::Player,
            CombatTarget::AdditionalOpponent(*attacker),
        )
        && combat.foresight_used_round != Some(combat.round)
        && matches_roll(roll, &expected)
        && *target == CombatTarget::AdditionalOpponent(*attacker)
        && *saved_condition == pending.condition
        && *dc == pending.dc
        && resolved.as_ref() == roll
        && *penalty_condition == pending.penalty_condition
        && penalty_roll.as_ref() == pending.penalty_roll.as_ref()
        && *success == (!pending.auto_failed && roll.total >= i16::from(pending.dc))
}

fn valid_additional_opponent_attack(
    state: &GameState,
    events: &[GameEvent],
    index: usize,
    pool_index: usize,
    roll: &DiceRoll,
    ruleset: &RulesetCatalog,
) -> bool {
    let Some(GameEvent::ForesightAdditionalOpponentAttackChosen {
        attacker,
        roll_index,
    }) = index.checked_sub(1).and_then(|prior| events.get(prior))
    else {
        return false;
    };
    let Some(combat) = state.combat.as_ref() else {
        return false;
    };
    let Some(pending) = combat
        .pending_additional_opponent_foresight
        .as_ref()
        .filter(|pending| pending.attacker == *attacker)
    else {
        return false;
    };
    let Some(definition) = combat
        .setup
        .additional_opponents
        .iter()
        .find(|definition| definition.id == *attacker)
    else {
        return false;
    };
    if !definition.targeting.visible
        || player_has_condition_tag(combat, ruleset, crate::ConditionTag::Blinded)
        || combat.area_blocks_sight_between(
            CombatTarget::Player,
            CombatTarget::AdditionalOpponent(*attacker),
        )
        || combat.foresight_used_round == Some(combat.round)
    {
        return false;
    }
    let expected = DiceRollRequest {
        label: format!("{} attack", definition.name),
        dice: vec![DiceGroup {
            count: 1,
            sides: 20,
        }],
        modifier: pending.attack_modifier,
        mode: crate::RollMode::Normal,
        drop_lowest: 0,
        drop_highest: 0,
        d20_floor: None,
    };
    let attack_resolved = matches!(events.get(index + 1), Some(GameEvent::CombatOpponentAttackResolved {
        attacker: resolved_attacker,
        total,
        ..
    }) if resolved_attacker == attacker && *total == roll.total);
    let reaction_offered = matches!(events.get(index + 1), Some(GameEvent::CombatReactionOffered { pending })
        if pending.attacker_opponent == Some(*attacker) && pending.roll == *roll);
    *roll_index == pool_index
        && matches_roll(roll, &expected)
        && (attack_resolved || reaction_offered)
}

fn valid_opponent_check(
    state: &GameState,
    events: &[GameEvent],
    index: usize,
    roll: &DiceRoll,
    ruleset: &RulesetCatalog,
) -> bool {
    let Some(combat) = state.combat.as_ref() else {
        return false;
    };
    if !can_observe_duel_opponent(state, ruleset) {
        return false;
    }
    let prior = index.checked_sub(1).and_then(|prior| events.get(prior));
    if matches!(prior, Some(GameEvent::SustainedSpellActionResolved { save, .. }) if save.as_ref() == roll)
    {
        return true;
    }
    if !matches!(prior, Some(GameEvent::DiceRolled { .. })) {
        return false;
    }
    match events.get(index + 1) {
        Some(GameEvent::CombatGrappleResolved { opponent_total, .. }) => {
            *opponent_total == roll.total
                && roll.request.label == format!("{} grapple defense", combat.setup.enemy_name)
        }
        Some(GameEvent::CombatDisarmResolved { opponent_total, .. }) => {
            *opponent_total == roll.total
                && roll.request.label == format!("{} disarm defense", combat.setup.enemy_name)
        }
        _ => false,
    }
}

fn valid_contest_check(events: &[GameEvent], index: usize, roll: &DiceRoll) -> bool {
    matches!(
        roll.request.label.as_str(),
        "Grapple: Strength (Athletics) check" | "Disarm: Strength (Athletics) check"
    ) && matches!(events.get(index + 1), Some(GameEvent::DiceRolled { .. }))
        && matches!(events.get(index + 2), Some(
            GameEvent::CombatGrappleResolved { player_total, .. }
                | GameEvent::CombatDisarmResolved { player_total, .. }
        ) if *player_total == roll.total)
}

/// Reconstructs a Foresight combat command and accepts only its exact event slice.
pub fn replay(
    state: &mut GameState,
    events: &[GameEvent],
    index: usize,
    runtime: &RuntimeRules<'_>,
    action: CombatAction,
    roll_index: usize,
    opponent: bool,
) -> Option<usize> {
    let target = events
        .get(index.saturating_add(1)..)
        .unwrap_or_default()
        .iter()
        .find_map(|event| match event {
            GameEvent::CombatAttackResolved {
                attacker: CombatActor::Player,
                target: Some(target),
                ..
            } => Some(*target),
            _ => None,
        })
        .unwrap_or(CombatTarget::Enemy);
    let command = if opponent {
        GameCommand::CombatActionWithOpponentForesight { action, roll_index }
    } else if target != CombatTarget::Enemy {
        GameCommand::CombatActionAtTargetWithForesight {
            action,
            target,
            roll_index,
        }
    } else {
        GameCommand::CombatActionWithForesight { action, roll_index }
    };
    let expected = handle_command_with_rng(state, &command, runtime, &mut rng_from_state(state));
    if !matches!(
        expected.first(),
        Some(
            GameEvent::ForesightCombatActionChosen { .. }
                | GameEvent::ForesightOpponentCheckChosen { .. }
        )
    ) || events.get(index..index.checked_add(expected.len())?) != Some(expected.as_slice())
    {
        return None;
    }
    apply_events_with_magic_rules_and_shop_locations(
        state,
        &expected[1..],
        runtime.inventory,
        runtime.loot,
        runtime.ruleset,
        runtime.magic,
        runtime.shop_locations,
        runtime.quests,
        &runtime.social.regions,
    );
    Some(expected.len())
}
