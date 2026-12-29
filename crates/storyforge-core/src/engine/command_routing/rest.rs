//! Route rest commands.

use super::super::tactical_mind;
use super::{
    ChaCha8Rng, CommandRoute, GameCommand, GameState, RuntimeRules, long_rest_cantrip,
    long_rest_mastery, rejected_command, rest, rest_with_preparation, short_rest,
    short_rest_hit_dice, short_rest_slot_recovery, short_rest_spell_exchange,
    use_magical_adrenaline,
};

// Each route receives only commands selected by the parent dispatcher.
pub(super) fn route(
    state: &GameState,
    command: &GameCommand,
    runtime_rules: &RuntimeRules<'_>,
    rng: &mut ChaCha8Rng,
) -> CommandRoute {
    CommandRoute::Continue(match command {
        GameCommand::Rest => rest(state, runtime_rules.ruleset, runtime_rules.inventory),
        GameCommand::RestWithPreparation { spells } => rest_with_preparation(
            state,
            runtime_rules.ruleset,
            runtime_rules.inventory,
            runtime_rules.magic,
            spells,
        )
        .unwrap_or_else(rejected_command),
        GameCommand::RestWithCantripExchange { spells, exchange } => long_rest_cantrip::resolve(
            state,
            runtime_rules.ruleset,
            runtime_rules.inventory,
            runtime_rules.magic,
            spells.as_deref(),
            exchange,
        )
        .unwrap_or_else(rejected_command),
        GameCommand::RestWithMasteryExchange {
            spells,
            exchange,
            cantrip,
        } => long_rest_mastery::resolve(
            state,
            runtime_rules.ruleset,
            runtime_rules.inventory,
            runtime_rules.magic,
            spells.as_deref(),
            exchange,
            cantrip.as_ref(),
        )
        .unwrap_or_else(rejected_command),
        GameCommand::ShortRest => short_rest(state, runtime_rules.ruleset),
        GameCommand::ShortRestWithSlotRecovery { slots } => {
            short_rest_slot_recovery::resolve(state, runtime_rules.ruleset, slots)
                .unwrap_or_else(rejected_command)
        }
        GameCommand::ShortRestWithHitDice { count, slots } => {
            short_rest_hit_dice::resolve(state, runtime_rules.ruleset, *count, slots, rng)
                .unwrap_or_else(rejected_command)
        }
        GameCommand::SpendShortRestHitDie => {
            short_rest_hit_dice::spend(state, runtime_rules.ruleset, None, rng)
                .unwrap_or_else(rejected_command)
        }
        GameCommand::SpendShortRestHitDieOf { sides } => {
            short_rest_hit_dice::spend(state, runtime_rules.ruleset, Some(*sides), rng)
                .unwrap_or_else(rejected_command)
        }
        GameCommand::ShortRestWithSpellExchange {
            exchange,
            hit_dice,
            slots,
        } => short_rest_spell_exchange::resolve(
            state,
            runtime_rules.ruleset,
            runtime_rules.magic,
            exchange,
            *hit_dice,
            slots,
            rng,
        )
        .unwrap_or_else(rejected_command),
        GameCommand::UseMagicalAdrenaline => {
            use_magical_adrenaline(state, runtime_rules.ruleset, rng)
        }
        GameCommand::UseTacticalMind { feature_index } => {
            tactical_mind::resolve(state, runtime_rules.ruleset, *feature_index, rng)
        }
        _ => unreachable!("command routed to the wrong handler"),
    })
}
