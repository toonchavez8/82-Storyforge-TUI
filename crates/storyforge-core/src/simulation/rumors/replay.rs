//! Replay validation for rumor knowledge transitions.

use super::model::{RumorConfidence, RumorEvent, RumorState};
use crate::GameState;
pub(super) fn apply_knowledge(state: &mut RumorState, event: &RumorEvent) -> bool {
    match event {
        RumorEvent::Seeded { actor, knowledge } => {
            let entries = state.known_by_actor.entry(actor.clone()).or_default();
            if entries.contains_key(&knowledge.rumor) {
                return false;
            }
            entries.insert(knowledge.rumor.clone(), knowledge.clone());
        }
        RumorEvent::Transmitted {
            speaker,
            listener,
            knowledge,
            previous_repetitions,
            ..
        } => {
            if speaker == listener
                || state
                    .known_by_actor
                    .get(listener)
                    .is_some_and(|entries| entries.contains_key(&knowledge.rumor))
            {
                return false;
            }
            let Some(source) = state
                .known_by_actor
                .get_mut(speaker)
                .and_then(|entries| entries.get_mut(&knowledge.rumor))
            else {
                return false;
            };
            if source.confidence == RumorConfidence::Disproved
                || source.repetitions != *previous_repetitions
            {
                return false;
            }
            source.repetitions = source.repetitions.saturating_add(1);
            state
                .known_by_actor
                .entry(listener.clone())
                .or_default()
                .insert(knowledge.rumor.clone(), knowledge.clone());
        }
        RumorEvent::Heard { actor, knowledge } => {
            if state.player_known.contains_key(&knowledge.rumor)
                || state
                    .known_by_actor
                    .get(actor)
                    .and_then(|entries| entries.get(&knowledge.rumor))
                    != Some(knowledge)
            {
                return false;
            }
            state
                .player_known
                .insert(knowledge.rumor.clone(), knowledge.clone());
        }
        RumorEvent::Disproved { actor, rumor, .. } => {
            let Some(known) = state
                .known_by_actor
                .get_mut(actor)
                .and_then(|entries| entries.get_mut(rumor))
            else {
                return false;
            };
            let Some(player) = state.player_known.get_mut(rumor) else {
                return false;
            };
            if known.confidence == RumorConfidence::Disproved {
                return false;
            }
            known.confidence = RumorConfidence::Disproved;
            player.confidence = RumorConfidence::Disproved;
        }
    }
    true
}

pub(in crate::simulation) fn apply(state: &mut GameState, event: &RumorEvent) {
    let occurred = match event {
        RumorEvent::Seeded { knowledge, .. }
        | RumorEvent::Transmitted { knowledge, .. }
        | RumorEvent::Heard { knowledge, .. } => Some(knowledge.heard_at),
        RumorEvent::Disproved { .. } => None,
    };
    if state
        .world
        .as_ref()
        .is_some_and(|world| occurred.is_none_or(|at| at <= world.clock.total_minutes))
    {
        apply_knowledge(&mut state.living_world.rumors, event);
    }
}
