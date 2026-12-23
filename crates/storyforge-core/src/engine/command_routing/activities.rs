//! Route activities commands.

use super::{
    ChaCha8Rng, CommandRoute, GameCommand, GameEvent, GameState, RuntimeRules, handle_exam_command,
    handle_game_quest_command, heroic_inspiration, rejected_command,
};

// Each route receives only commands selected by the parent dispatcher.
pub(super) fn route(
    state: &GameState,
    command: &GameCommand,
    runtime_rules: &RuntimeRules<'_>,
    rng: &mut ChaCha8Rng,
) -> CommandRoute {
    CommandRoute::Continue(match command {
        GameCommand::Puzzle(command) => match crate::puzzle::plan(
            state,
            runtime_rules.quests,
            runtime_rules.inventory,
            command,
        ) {
            Ok(transition) => vec![GameEvent::PuzzleChanged(Box::new(transition))],
            Err(reason) => rejected_command(reason),
        },
        GameCommand::Exam(command) => handle_exam_command(
            state,
            runtime_rules.quests,
            runtime_rules.ruleset,
            &runtime_rules.social.regions,
            command,
            rng,
        ),
        GameCommand::ExamWithHeroicInspiration { command, die_index } => {
            heroic_inspiration::plan_exam(state, runtime_rules, command, *die_index, rng)
        }
        GameCommand::QuestSchool(command) => handle_game_quest_command(
            state,
            runtime_rules.ruleset,
            runtime_rules.quests,
            &runtime_rules.social.regions,
            command,
        ),
        _ => unreachable!("command routed to the wrong handler"),
    })
}
