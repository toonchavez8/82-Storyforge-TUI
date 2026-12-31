//! Route relationships commands.

mod presence;
mod veela_charm;

use super::{
    ChaCha8Rng, CommandRoute, GameCommand, GameEvent, GameState, RuntimeRules, rejected_command,
    scene_effect_events,
};

// Each route receives only commands selected by the parent dispatcher.
pub(super) fn route(
    state: &GameState,
    command: &GameCommand,
    runtime_rules: &RuntimeRules<'_>,
    rng: &mut ChaCha8Rng,
) -> CommandRoute {
    CommandRoute::Continue(match command {
        GameCommand::Relationship(command) => {
            if let Some(events) = veela_charm::resolve(state, command.as_ref(), runtime_rules, rng)
            {
                return CommandRoute::Exit(events);
            }
            if matches!(
                command.as_ref(),
                crate::RelationshipCommand::ListenRumor { .. }
                    | crate::RelationshipCommand::DisproveRumor { .. }
            ) {
                let Some(world) = runtime_rules.living_world else {
                    return CommandRoute::Exit(rejected_command(
                        "the living-world catalog is unavailable".into(),
                    ));
                };
                let result = match command.as_ref() {
                    crate::RelationshipCommand::ListenRumor { actor, rumor } => {
                        world.rumors.plan_hear(world, state, actor, rumor)
                    }
                    crate::RelationshipCommand::DisproveRumor {
                        actor,
                        rumor,
                        evidence,
                    } => world
                        .rumors
                        .plan_disprove(world, state, actor, rumor, evidence),
                    _ => unreachable!(),
                };
                return CommandRoute::Exit(match result {
                    Ok(event) => vec![GameEvent::LivingWorld(
                        crate::simulation::LivingWorldEvent::Rumor(Box::new(event)),
                    )],
                    Err(reason) => rejected_command(reason),
                });
            }
            let relationships = &runtime_rules.social.relationships;
            if presence::actor_unavailable(
                state,
                command.as_ref(),
                relationships,
                runtime_rules.living_world,
            ) {
                return CommandRoute::Exit(rejected_command(
                    "this actor is unavailable here".into(),
                ));
            }
            if matches!(command.as_ref(), crate::RelationshipCommand::Interact { action } if runtime_rules.social.companions.is_approval(action))
            {
                return CommandRoute::Exit(rejected_command(
                    "use the companion approval action".into(),
                ));
            }
            match runtime_rules.social.relationships.plan_with_inventory(
                state,
                command,
                runtime_rules.inventory,
            ) {
                Ok(event) => {
                    let milestone = if let crate::RelationshipEvent::MilestoneReached {
                        milestone,
                        ..
                    } = &event
                    {
                        runtime_rules.social.relationships.milestone(milestone)
                    } else {
                        None
                    };
                    let mut events = vec![GameEvent::Relationship(Box::new(event))];
                    if let Some(milestone) = milestone {
                        match scene_effect_events(
                            state,
                            &milestone.effects,
                            &runtime_rules.ruleset.experience,
                        ) {
                            Ok(effects) => events.extend(effects),
                            Err(reason) => return CommandRoute::Exit(rejected_command(reason)),
                        }
                        events.push(GameEvent::SceneEntered {
                            from: state.active_scene.clone(),
                            to: milestone.scene.clone(),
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
