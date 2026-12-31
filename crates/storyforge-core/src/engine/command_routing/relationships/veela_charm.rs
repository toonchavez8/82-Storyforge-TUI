//! Route the ruleset-backed social Veela Charm command.

use crate::{GameEvent, RelationshipCommand};

/// Returns charm events when this is the social charm command.
pub(super) fn resolve(
    state: &crate::GameState,
    command: &RelationshipCommand,
    runtime_rules: &super::super::super::RuntimeRules<'_>,
    rng: &mut super::super::super::ChaCha8Rng,
) -> Option<Vec<GameEvent>> {
    let RelationshipCommand::UseVeelaCharm { actor } = command else {
        return None;
    };
    Some(super::super::super::social_charm::resolve(
        state,
        runtime_rules.ruleset,
        &runtime_rules.social.relationships,
        runtime_rules.living_world,
        actor,
        rng,
    ))
}
