//! Derive relationship events from validated combat evidence.

use super::timed_condition_events::player_harmed_target;
use crate::{
    CombatTarget, CompanionAction, CompanionEvent, GameEvent, GameState, VeelaCharmHarmSource,
};

/// Ends a linked social Veela Charm after the player or a companion deals damage.
///
/// The duel setup carries the campaign actor identity. Older and unrelated duels
/// omit it, so their combat damage cannot change relationship history.
pub(super) fn append_social_harm_events(state: &GameState, events: &mut Vec<GameEvent>) {
    let Some(combat) = state.combat.as_ref() else {
        return;
    };
    let Some(actor) = &combat.setup.enemy_relationship_actor else {
        return;
    };

    // Spell applications retain nested damage snapshots; direct hit-point
    // changes also need evidence of a player attack or action.
    let source = if player_harmed_target(events, CombatTarget::Enemy) {
        Some(VeelaCharmHarmSource::Player)
    } else {
        events.iter().find_map(|event| {
            let GameEvent::Companion(event) = event else {
                return None;
            };
            let CompanionEvent::TurnResolved(turn) = event.as_ref() else {
                return None;
            };
            (turn.action == CompanionAction::Strike && turn.current_hp < turn.previous_hp)
                .then(|| VeelaCharmHarmSource::Companion(turn.actor.clone()))
        })
    };
    let Some(source) = source else {
        return;
    };
    if let Some(event) = crate::RelationshipRules::charm_ended_by_harm(state, actor, source) {
        events.push(GameEvent::Relationship(Box::new(event)));
    }
}
