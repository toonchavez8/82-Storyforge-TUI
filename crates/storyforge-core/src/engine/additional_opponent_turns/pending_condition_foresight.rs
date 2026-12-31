//! Resolve a paused added-opponent condition save and resume its turn.

use super::super::{
    ChaCha8Rng, CombatTarget, GameEvent, GameState, RulesetCatalog, foresight_combat,
    foresight_pool_size, player_has_condition_tag, project_conditions_from_events,
    rejected_command, roll_attack_with_mode,
};

mod continuation;
mod movement;

use continuation::{ConditionSaveContinuation, continue_after_condition_save};

/// Resolves a stored or normal condition-save d20 and continues the same response.
pub(in crate::engine) fn resolve_pending_additional_opponent_condition_foresight(
    state: &GameState,
    roll_index: Option<usize>,
    ruleset: &RulesetCatalog,
    rng: &mut ChaCha8Rng,
) -> Vec<GameEvent> {
    let Some(combat) = state.combat.as_ref() else {
        return rejected_command("there is no pending added-opponent condition save".into());
    };
    let Some(pending) = combat
        .pending_additional_opponent_condition_foresight
        .as_ref()
    else {
        return rejected_command("there is no pending added-opponent condition save".into());
    };
    if pending.movement_trigger.is_some() {
        return movement::resolve_pending_movement_condition_foresight(
            state, roll_index, ruleset, rng,
        );
    }
    let timing = pending.timing;
    let Some(definition) = combat
        .setup
        .additional_opponents
        .iter()
        .find(|definition| definition.id == pending.attacker)
    else {
        return rejected_command("the pending condition save has no encounter opponent".into());
    };
    if roll_index.is_some()
        && (!definition.targeting.visible
            || player_has_condition_tag(combat, ruleset, crate::ConditionTag::Blinded)
            || combat.area_blocks_sight_between(
                CombatTarget::Player,
                CombatTarget::AdditionalOpponent(pending.attacker),
            )
            || foresight_pool_size(state, ruleset).is_none()
            || combat.foresight_used_round == Some(combat.round))
    {
        return rejected_command("Foresight is unavailable for this condition save".into());
    }

    let value = match roll_index {
        Some(index) => {
            let Some(value) = state.foresight_rolls.get(index).copied() else {
                return rejected_command("that Foresight roll is unavailable".into());
            };
            value
        }
        None => 0,
    };
    let label = condition_save_label(ruleset, &pending.condition, &pending.ability, timing);
    let roll = if roll_index.is_some() {
        let Some((roll, _)) = foresight_combat::roll(
            rng,
            &label,
            pending.modifier,
            pending.mode,
            roll_index.map(|index| (index, value)),
        ) else {
            return rejected_command(
                "the selected Foresight roll could not replace this save".into(),
            );
        };
        roll
    } else {
        let Some(roll) = roll_attack_with_mode(rng, &label, pending.modifier, pending.mode) else {
            return rejected_command("the condition save could not be rolled".into());
        };
        roll
    };
    let (events, success) = condition_save_resolution_events(pending, timing, roll_index, roll);

    let mut projected_state = state.clone();
    for (index, event) in events.iter().enumerate() {
        if matches!(event, GameEvent::ForesightCombatRollUsed { .. }) {
            foresight_combat::apply(&mut projected_state, &events, index, ruleset);
        }
    }
    let Some(mut projected_combat) = projected_state.combat.clone() else {
        return rejected_command("the pending condition save has no active duel".into());
    };
    projected_combat.pending_additional_opponent_condition_foresight = None;
    projected_combat.conditions = project_conditions_from_events(
        &events,
        CombatTarget::AdditionalOpponent(pending.attacker),
        projected_combat.conditions,
    );
    projected_state.combat = Some(projected_combat.clone());
    let next_condition_index = pending
        .condition_index
        .saturating_add(usize::from(!success));

    continue_after_condition_save(ConditionSaveContinuation {
        events,
        state: &mut projected_state,
        combat: &mut projected_combat,
        pending,
        timing,
        ruleset,
        rng,
        next_condition_index,
    })
}

fn condition_save_resolution_events(
    pending: &crate::PendingAdditionalOpponentConditionForesight,
    timing: crate::ConditionSaveTiming,
    roll_index: Option<usize>,
    roll: crate::DiceRoll,
) -> (Vec<GameEvent>, bool) {
    let success = !pending.auto_failed && roll.total >= i16::from(pending.dc);
    let mut events = Vec::with_capacity(4);
    if roll_index.is_none() {
        events.push(GameEvent::CombatReactionDeclined);
    }
    if let Some(index) = roll_index {
        events.push(GameEvent::ForesightAdditionalOpponentConditionSaveChosen {
            attacker: pending.attacker,
            roll_index: index,
        });
        events.push(GameEvent::ForesightCombatRollUsed {
            index,
            roll: Box::new(roll.clone()),
        });
    } else {
        events.push(GameEvent::DiceRolled {
            roll: Box::new(roll.clone()),
        });
    }
    events.push(GameEvent::CombatConditionSaveResolved {
        target: CombatTarget::AdditionalOpponent(pending.attacker),
        condition: pending.condition.clone(),
        roll: Box::new(roll),
        dc: pending.dc,
        timing,
        penalty_condition: pending.penalty_condition.clone(),
        penalty_roll: pending.penalty_roll.clone(),
        success,
    });
    (events, success)
}

fn condition_save_label(
    ruleset: &RulesetCatalog,
    condition: &crate::ContentId,
    ability: &crate::ContentId,
    timing: crate::ConditionSaveTiming,
) -> String {
    let condition_name = ruleset
        .conditions
        .iter()
        .find(|definition| definition.id == *condition)
        .map_or(condition.as_str(), |definition| definition.title.as_str());
    let ability_name = ruleset
        .abilities
        .iter()
        .find(|definition| definition.id == *ability)
        .map_or(ability.as_str(), |definition| definition.title.as_str());
    format!(
        "{condition_name}: {ability_name} save {}",
        match timing {
            crate::ConditionSaveTiming::StartOfTurn => "at start of turn",
            crate::ConditionSaveTiming::EndOfTurn => "at end of turn",
            crate::ConditionSaveTiming::SpendAction => "by spending an action",
        }
    )
}
