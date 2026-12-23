//! Route relationships commands.

use super::{
    ChaCha8Rng, CommandRoute, GameCommand, GameEvent, GameState, RuntimeRules, rejected_command,
    scene_effect_events,
};

// Each route receives only commands selected by the parent dispatcher.
pub(super) fn route(
    state: &GameState,
    command: &GameCommand,
    runtime_rules: &RuntimeRules<'_>,
    _rng: &mut ChaCha8Rng,
) -> CommandRoute {
    CommandRoute::Continue(match command {
        GameCommand::Relationship(command) => {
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
            let actor = match command.as_ref() {
                crate::RelationshipCommand::GiveGift { actor, .. }
                | crate::RelationshipCommand::TeachCipher { actor, .. }
                | crate::RelationshipCommand::MarkMemoryDiscussed { actor, .. } => Some(actor),
                crate::RelationshipCommand::Interact { action } => relationships
                    .actions()
                    .find(|entry| &entry.id == action)
                    .map(|entry| &entry.actor),
                crate::RelationshipCommand::ClaimMilestone { milestone } => {
                    relationships.milestone(milestone).map(|entry| &entry.actor)
                }
                crate::RelationshipCommand::ListenRumor { .. }
                | crate::RelationshipCommand::DisproveRumor { .. } => None,
            };
            if let (Some(world), Some(actor)) = (runtime_rules.living_world, actor)
                && !world.actor_present(state, actor)
            {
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
