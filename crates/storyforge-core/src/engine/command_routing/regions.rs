//! Route regions commands.

use super::{
    ChaCha8Rng, CommandRoute, GameCommand, GameEvent, GameState, RuntimeRules, rejected_command,
};

// Each route receives only commands selected by the parent dispatcher.
pub(super) fn route(
    state: &GameState,
    command: &GameCommand,
    runtime_rules: &RuntimeRules<'_>,
    _rng: &mut ChaCha8Rng,
) -> CommandRoute {
    CommandRoute::Continue(match command {
        GameCommand::Region(command) => {
            match runtime_rules
                .social
                .regions
                .plan(state, &runtime_rules.social.factions, command)
            {
                Ok(events) => events
                    .into_iter()
                    .map(|event| GameEvent::Region(Box::new(event)))
                    .collect(),
                Err(reason) => rejected_command(reason),
            }
        }
        GameCommand::Faction(command) => {
            let mut projected = state.clone();
            let sync = match runtime_rules.social.regions.sync(&projected) {
                Ok(events) => events,
                Err(reason) => return CommandRoute::Exit(rejected_command(reason)),
            };
            let mut events = Vec::new();
            for event in sync {
                if !runtime_rules.social.regions.apply(
                    &mut projected,
                    &runtime_rules.social.factions,
                    &event,
                ) {
                    return CommandRoute::Exit(rejected_command(
                        "regional income could not be synchronized".into(),
                    ));
                }
                events.push(GameEvent::Region(Box::new(event)));
            }
            let event = match runtime_rules.social.factions.plan(&projected, command) {
                Ok(event) => event,
                Err(reason) => return CommandRoute::Exit(rejected_command(reason)),
            };
            crate::FactionRules::apply(&mut projected, &event);
            events.push(GameEvent::Faction(Box::new(event)));
            match runtime_rules.social.regions.sync(&projected) {
                Ok(sync) => events.extend(
                    sync.into_iter()
                        .map(|event| GameEvent::Region(Box::new(event))),
                ),
                Err(reason) => return CommandRoute::Exit(rejected_command(reason)),
            }
            events
        }
        _ => unreachable!("command routed to the wrong handler"),
    })
}
