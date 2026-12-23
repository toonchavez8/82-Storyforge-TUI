//! Route travel commands.

use super::{
    ChaCha8Rng, CommandRoute, GameCommand, GameEvent, GameState, RuntimeRules, advance_journey,
    dismiss_world_condition, rejected_command, start_travel, wait_at_location,
};

// Each route receives only commands selected by the parent dispatcher.
pub(super) fn route(
    state: &GameState,
    command: &GameCommand,
    runtime_rules: &RuntimeRules<'_>,
    rng: &mut ChaCha8Rng,
) -> CommandRoute {
    CommandRoute::Continue(match command {
        GameCommand::StartTravel { journey } => start_travel(
            state,
            journey,
            crate::TravelPace::Normal,
            runtime_rules.ruleset,
            &runtime_rules.social.regions,
            rng,
        ),
        GameCommand::StartTravelAtPace { journey, pace } => start_travel(
            state,
            journey,
            *pace,
            runtime_rules.ruleset,
            &runtime_rules.social.regions,
            rng,
        ),
        GameCommand::AdvanceJourney => advance_journey(state),
        GameCommand::Wait { minutes } => wait_at_location(state, runtime_rules.ruleset, *minutes),
        GameCommand::GatherResource { node } => {
            let Some(definition) = runtime_rules.living_world.and_then(|world| {
                world
                    .resources
                    .iter()
                    .find(|definition| &definition.id == node)
            }) else {
                return CommandRoute::Exit(rejected_command("unknown resource node".into()));
            };
            match crate::simulation::plan_gather(state, definition, runtime_rules.inventory) {
                Ok(event) => vec![GameEvent::LivingWorld(
                    crate::simulation::LivingWorldEvent::Resource(Box::new(event)),
                )],
                Err(reason) => rejected_command(reason),
            }
        }
        GameCommand::DismissWorldCondition { condition } => {
            dismiss_world_condition(state, runtime_rules.ruleset, condition)
        }
        _ => unreachable!("command routed to the wrong handler"),
    })
}
