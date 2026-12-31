//! Check whether a relationship command's actor is present in this scene.

use crate::{GameState, RelationshipCommand, RelationshipRules};

pub(super) fn actor_unavailable(
    state: &GameState,
    command: &RelationshipCommand,
    relationships: &RelationshipRules,
    world: Option<&crate::simulation::LivingWorldDefinition>,
) -> bool {
    let actor = match command {
        RelationshipCommand::GiveGift { actor, .. }
        | RelationshipCommand::TeachCipher { actor, .. }
        | RelationshipCommand::MarkMemoryDiscussed { actor, .. }
        | RelationshipCommand::UseVeelaCharm { actor } => Some(actor),
        RelationshipCommand::Interact { action } => relationships
            .actions()
            .find(|entry| &entry.id == action)
            .map(|entry| &entry.actor),
        RelationshipCommand::ClaimMilestone { milestone } => {
            relationships.milestone(milestone).map(|entry| &entry.actor)
        }
        RelationshipCommand::ListenRumor { .. } | RelationshipCommand::DisproveRumor { .. } => None,
    };
    matches!((world, actor), (Some(world), Some(actor)) if !world.actor_present(state, actor))
}
