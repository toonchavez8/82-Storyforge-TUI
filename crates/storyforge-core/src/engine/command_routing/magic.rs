//! Route magic commands.

use super::{
    ChaCha8Rng, CommandRoute, GameCommand, GameState, RuntimeRules, handle_flexible_casting,
    handle_game_item_command, handle_game_magic_command, handle_game_ritual_spell_cast,
    handle_game_targeted_spell_command,
};

// Each route receives only commands selected by the parent dispatcher.
pub(super) fn route(
    state: &GameState,
    command: &GameCommand,
    runtime_rules: &RuntimeRules<'_>,
    rng: &mut ChaCha8Rng,
) -> CommandRoute {
    CommandRoute::Continue(match command {
        GameCommand::Item(item_command) => {
            handle_game_item_command(state, runtime_rules, rng, item_command)
        }
        GameCommand::Magic(magic_command) => handle_game_magic_command(
            state,
            runtime_rules.ruleset,
            runtime_rules.magic,
            magic_command,
        ),
        GameCommand::FlexibleCasting { action } => {
            handle_flexible_casting(state, runtime_rules.ruleset, *action)
        }
        GameCommand::CastRitualSpellAtTarget {
            spell,
            character_level,
        } => handle_game_ritual_spell_cast(
            state,
            runtime_rules.ruleset,
            runtime_rules.magic,
            spell,
            *character_level,
            rng,
        ),
        GameCommand::CastSpellAtTarget { .. }
        | GameCommand::CastSpellAtTargets { .. }
        | GameCommand::CastFreeSpellAtTarget { .. }
        | GameCommand::CastSpellAtTargetWithMetamagic { .. }
        | GameCommand::CastFreeSpellAtTargetWithMetamagic { .. }
        | GameCommand::CastSpellAtTargetWithAdjustments { .. }
        | GameCommand::CastSpellAtAreaPoint { .. } => handle_game_targeted_spell_command(
            state,
            runtime_rules.ruleset,
            runtime_rules.magic,
            command,
            rng,
            None,
        ),
        _ => unreachable!("command routed to the wrong handler"),
    })
}
