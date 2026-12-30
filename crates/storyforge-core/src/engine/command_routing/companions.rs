//! Route companions commands.

use super::{
    ChaCha8Rng, CommandRoute, GameCommand, GameEvent, GameState, RuntimeRules, companion_combat,
    rejected_command,
};

// Each route receives only commands selected by the parent dispatcher.
pub(super) fn route(
    state: &GameState,
    command: &GameCommand,
    runtime_rules: &RuntimeRules<'_>,
    rng: &mut ChaCha8Rng,
) -> CommandRoute {
    CommandRoute::Continue(match command {
        GameCommand::Companion(command) => {
            if let crate::CompanionCommand::Recruit { actor } = command.as_ref()
                && state.companion_world.is_away(actor)
            {
                return CommandRoute::Exit(rejected_command(
                    "recall the companion and wait for their return first".into(),
                ));
            }
            if matches!(
                command.as_ref(),
                crate::CompanionCommand::WithForesight { .. }
                    | crate::CompanionCommand::ActDirect { .. }
                    | crate::CompanionCommand::ConfirmSuggested { .. }
                    | crate::CompanionCommand::ActAutonomous { .. }
            ) {
                // Companion turns need the shared harm-condition transition after resolution.
                return CommandRoute::Continue(companion_combat::handle(
                    state,
                    &runtime_rules.social.companions,
                    runtime_rules.ruleset,
                    runtime_rules.inventory,
                    command,
                    rng,
                ));
            }
            match runtime_rules.social.companions.plan(
                state,
                &runtime_rules.social.relationships,
                command,
            ) {
                Ok(event) => {
                    let mut events = vec![GameEvent::Companion(Box::new(event.clone()))];
                    if let crate::CompanionEvent::Departed { scene, .. }
                    | crate::CompanionEvent::ConversationStarted { scene, .. } = event
                    {
                        events.push(GameEvent::SceneEntered {
                            from: state.active_scene.clone(),
                            to: scene,
                        });
                    }
                    events
                }
                Err(reason) => rejected_command(reason),
            }
        }
        GameCommand::CompanionWorld(command) => {
            match runtime_rules.social.companion_world.plan(
                state,
                &runtime_rules.social.relationships,
                command,
            ) {
                Ok(event) => {
                    let scene = event.changes.scene.clone();
                    let mut events = vec![GameEvent::CompanionWorld(Box::new(event))];
                    if let Some(to) = scene {
                        events.push(GameEvent::SceneEntered {
                            from: state.active_scene.clone(),
                            to,
                        });
                    }
                    events
                }
                Err(reason) => rejected_command(reason),
            }
        }
        _ => unreachable!("command routed to the wrong handler"),
    })
}
