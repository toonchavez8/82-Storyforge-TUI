//! Route combat commands.

use super::{
    ChaCha8Rng, CommandRoute, GameCommand, GameEvent, GameState, RuntimeRules, action_surge,
    decline_combat_reaction, deflect_pending_hostile_spell, foresight_combat, foresight_spell,
    resist_pending_combat_condition, resolve_combat_action, resolve_combat_action_at_target,
    resolve_prepared_counter, roll_request, start_duel, use_protection_reaction,
};

// Each route receives only commands selected by the parent dispatcher.
#[expect(
    clippy::too_many_lines,
    reason = "all combat command variants share the same transactional routing"
)]
pub(super) fn route(
    state: &GameState,
    command: &GameCommand,
    runtime_rules: &RuntimeRules<'_>,
    rng: &mut ChaCha8Rng,
) -> CommandRoute {
    CommandRoute::Continue(match command {
        GameCommand::UseActionSurge { feature_index } => {
            action_surge::resolve(state, runtime_rules.ruleset, *feature_index)
        }
        GameCommand::RollDice { request } => roll_request(request, rng),
        GameCommand::StartDuel { setup } => start_duel(state, setup, runtime_rules.ruleset, rng),
        GameCommand::CombatAction { action } => {
            let mut candidate_rng = rng.clone();
            let events = resolve_combat_action(
                state,
                *action,
                runtime_rules.ruleset,
                runtime_rules.inventory,
                &mut candidate_rng,
                None,
                None,
            );
            if !matches!(events.first(), Some(GameEvent::CommandRejected { .. })) {
                *rng = candidate_rng;
            }
            events
        }
        GameCommand::CombatActionAtTarget { action, target } => {
            let mut candidate_rng = rng.clone();
            let events = resolve_combat_action_at_target(
                state,
                *action,
                *target,
                runtime_rules.ruleset,
                runtime_rules.inventory,
                &mut candidate_rng,
                None,
                None,
            );
            if !matches!(events.first(), Some(GameEvent::CommandRejected { .. })) {
                *rng = candidate_rng;
            }
            events
        }
        GameCommand::CombatActionAtTargetWithForesight {
            action,
            target,
            roll_index,
        } => {
            let mut candidate_rng = rng.clone();
            let events = foresight_combat::plan_at_target(
                state,
                *action,
                *target,
                *roll_index,
                runtime_rules.ruleset,
                runtime_rules.inventory,
                &mut candidate_rng,
                false,
            );
            if !matches!(events.first(), Some(GameEvent::CommandRejected { .. })) {
                *rng = candidate_rng;
            }
            events
        }
        GameCommand::CombatActionWithForesight { action, roll_index }
        | GameCommand::CombatActionWithOpponentForesight { action, roll_index } => {
            let mut candidate_rng = rng.clone();
            let events = foresight_combat::plan(
                state,
                *action,
                *roll_index,
                runtime_rules.ruleset,
                runtime_rules.inventory,
                &mut candidate_rng,
                matches!(
                    command,
                    GameCommand::CombatActionWithOpponentForesight { .. }
                ),
            );
            if !matches!(events.first(), Some(GameEvent::CommandRejected { .. })) {
                *rng = candidate_rng;
            }
            events
        }
        GameCommand::UseAdditionalOpponentAttackForesight { roll_index } => {
            let mut candidate_rng = rng.clone();
            let events = super::super::resolve_pending_additional_opponent_attack_foresight(
                state,
                Some(*roll_index),
                runtime_rules.ruleset,
                &mut candidate_rng,
            );
            if !matches!(events.first(), Some(GameEvent::CommandRejected { .. })) {
                *rng = candidate_rng;
            }
            events
        }
        GameCommand::UseAdditionalOpponentConditionSaveForesight { roll_index } => {
            let mut candidate_rng = rng.clone();
            let events = super::super::resolve_pending_additional_opponent_condition_foresight(
                state,
                Some(*roll_index),
                runtime_rules.ruleset,
                &mut candidate_rng,
            );
            if !matches!(events.first(), Some(GameEvent::CommandRejected { .. })) {
                *rng = candidate_rng;
            }
            events
        }
        GameCommand::CastSpellAtTargetWithForesight { .. }
        | GameCommand::CastAdjustedSpellWithForesight { .. } => {
            let mut candidate_rng = rng.clone();
            let events = foresight_spell::plan(state, command, runtime_rules, &mut candidate_rng);
            if !matches!(events.first(), Some(GameEvent::CommandRejected { .. })) {
                *rng = candidate_rng;
            }
            events
        }
        GameCommand::DeclineCombatReaction => {
            let mut candidate_rng = rng.clone();
            let events = decline_combat_reaction(state, runtime_rules.ruleset, &mut candidate_rng);
            if !matches!(events.first(), Some(GameEvent::CommandRejected { .. })) {
                *rng = candidate_rng;
            }
            events
        }
        GameCommand::UseProtectionReaction => {
            let mut candidate_rng = rng.clone();
            let events = use_protection_reaction(state, runtime_rules.ruleset, &mut candidate_rng);
            if !matches!(events.first(), Some(GameEvent::CommandRejected { .. })) {
                *rng = candidate_rng;
            }
            events
        }
        GameCommand::UsePreparedCounter => {
            let mut candidate_rng = rng.clone();
            let events = resolve_prepared_counter(state, runtime_rules.ruleset, &mut candidate_rng);
            if !matches!(events.first(), Some(GameEvent::CommandRejected { .. })) {
                *rng = candidate_rng;
            }
            events
        }
        GameCommand::ResolveCombatReaction { .. } => {
            unreachable!("reaction commands are handled before normal command dispatch")
        }
        GameCommand::DeflectHostileSpell { redirect_target } => {
            let mut candidate_rng = rng.clone();
            let events = deflect_pending_hostile_spell(
                state,
                *redirect_target,
                runtime_rules.ruleset,
                &mut candidate_rng,
            );
            if !matches!(events.first(), Some(GameEvent::CommandRejected { .. })) {
                *rng = candidate_rng;
            }
            events
        }
        GameCommand::ResistCombatCondition { condition } => {
            resist_pending_combat_condition(state, condition, runtime_rules.ruleset, rng)
        }
        _ => unreachable!("command routed to the wrong handler"),
    })
}
