//! Replay validation for social effects ended by combat harm.

use super::super::timed_condition_events::player_harmed_target;
use crate::{
    CombatTarget, CompanionAction, CompanionEvent, GameEvent, GameState, RelationshipEvent,
    RelationshipRules, VeelaCharmHarmSource,
};

/// Validates and applies an early Veela Charm end after its combat evidence.
pub(in crate::engine) fn apply_veela_charm_harm(
    state: &mut GameState,
    preceding_events: &[GameEvent],
    event: &RelationshipEvent,
    relationships: &RelationshipRules,
) -> bool {
    let RelationshipEvent::VeelaCharmEndedByHarm { actor, source, .. } = event else {
        return false;
    };
    let linked_to_primary_opponent = state
        .combat
        .as_ref()
        .is_some_and(|combat| combat.setup.enemy_relationship_actor.as_ref() == Some(actor));
    if !linked_to_primary_opponent || !source_is_recorded(preceding_events, source) {
        return false;
    }
    let expected = RelationshipRules::charm_ended_by_harm(state, actor, source.clone());
    if expected.as_ref() != Some(event) {
        return false;
    }
    relationships.apply(state, event);
    true
}

fn source_is_recorded(events: &[GameEvent], source: &VeelaCharmHarmSource) -> bool {
    match source {
        VeelaCharmHarmSource::Player => player_harmed_target(events, CombatTarget::Enemy),
        VeelaCharmHarmSource::Companion(companion) => events.iter().any(|event| {
            matches!(
                event,
                GameEvent::Companion(event)
                    if matches!(
                        event.as_ref(),
                        CompanionEvent::TurnResolved(turn)
                            if &turn.actor == companion
                                && turn.action == CompanionAction::Strike
                                && turn.current_hp < turn.previous_hp
                    )
            )
        }),
    }
}
