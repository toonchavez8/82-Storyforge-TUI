use std::collections::BTreeSet;

use crate::{
    AtomicEffect, CharacterAggregate, ContentId, GameEvent, GameState, RulesetCatalog, WorldClock,
};

/// The most recent time a scene was observed within a feature's recall window.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SceneMemory {
    /// Scene whose narrative can be recalled.
    pub scene: ContentId,
    /// Last time the character was present in the scene.
    pub last_seen: WorldClock,
}

/// Returns the longest scene recall window granted by active features.
#[must_use]
pub fn scene_recall_days(character: &CharacterAggregate, catalog: &RulesetCatalog) -> Option<u8> {
    catalog
        .features
        .iter()
        .filter(|feature| character.features.contains(&feature.id))
        .flat_map(|feature| &feature.effects)
        .filter_map(|effect| match effect {
            AtomicEffect::RecallSeenScenes { days } => Some(*days),
            _ => None,
        })
        .max()
}

/// Reconstructs recent scene visits from the saved event log and world clock.
/// Visits are ordered newest first, with repeated scenes included once.
/// Inconsistent or older incomplete histories stop at the last reliable event.
#[must_use]
pub fn recent_scene_memories(state: &GameState, catalog: &RulesetCatalog) -> Vec<SceneMemory> {
    let Some(days) = state
        .character
        .as_ref()
        .and_then(|character| scene_recall_days(character, catalog))
    else {
        return Vec::new();
    };
    let Some(world) = &state.world else {
        return Vec::new();
    };
    let now = world.clock.total_minutes;
    let mut trace = MemoryTrace {
        cursor: now,
        oldest: now.saturating_sub(u64::from(days) * 1_440),
        scene: state.active_scene.clone(),
        seen: BTreeSet::new(),
        memories: Vec::new(),
    };
    trace.record();
    trace.walk_back(&state.event_log);
    trace.memories
}

struct MemoryTrace {
    cursor: u64,
    oldest: u64,
    scene: ContentId,
    seen: BTreeSet<ContentId>,
    memories: Vec<SceneMemory>,
}

impl MemoryTrace {
    fn record(&mut self) {
        if self.cursor >= self.oldest && self.seen.insert(self.scene.clone()) {
            self.memories.push(SceneMemory {
                scene: self.scene.clone(),
                last_seen: WorldClock {
                    total_minutes: self.cursor,
                },
            });
        }
    }

    fn walk_back(&mut self, events: &[GameEvent]) -> bool {
        for event in events.iter().rev() {
            if self.cursor < self.oldest {
                return false;
            }
            match event {
                GameEvent::SceneEntered { from, to } => {
                    if *to != self.scene {
                        return false;
                    }
                    self.scene = from.clone();
                    self.record();
                }
                GameEvent::ClockAdvanced { minutes } => {
                    let Some(previous) = self.cursor.checked_sub(u64::from(*minutes)) else {
                        return false;
                    };
                    self.cursor = previous;
                }
                GameEvent::RitualCastingTimeElapsed {
                    previous_minute,
                    current_minute,
                    clock_events,
                    ..
                } => {
                    if self.cursor != *current_minute
                        || !self.walk_back(clock_events)
                        || self.cursor != *previous_minute
                    {
                        return false;
                    }
                }
                // A newly installed world starts a separate timeline.
                GameEvent::WorldInstalled { .. } => return false,
                _ => {}
            }
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{FeatureDefinition, WorldState};

    fn id(value: &str) -> ContentId {
        ContentId::new(value).unwrap()
    }

    fn fixture() -> (GameState, RulesetCatalog) {
        let feature = id("test.feature.recall");
        let mut catalog = RulesetCatalog::default();
        catalog.features.push(FeatureDefinition {
            id: feature.clone(),
            title: "Recall".into(),
            description: String::new(),
            prerequisites: vec![],
            effects: vec![AtomicEffect::RecallSeenScenes { days: 30 }],
        });
        let mut character = CharacterAggregate::new(id("test.ruleset"), "test".into());
        character.features.insert(feature);
        let mut state = GameState::new(id("test.scene.c"));
        state.character = Some(character);
        state.world = Some(WorldState::new(id("test.location"), true, vec![]));
        (state, catalog)
    }

    fn enter(from: &str, to: &str) -> GameEvent {
        GameEvent::SceneEntered {
            from: id(from),
            to: id(to),
        }
    }

    #[test]
    fn recall_tracks_latest_visits_and_nested_clock_events() {
        let (mut state, catalog) = fixture();
        state.world.as_mut().unwrap().clock.total_minutes = 71;
        state.event_log = vec![
            enter("test.scene.a", "test.scene.b"),
            GameEvent::ClockAdvanced { minutes: 60 },
            GameEvent::RitualCastingTimeElapsed {
                spell: id("test.spell"),
                previous_minute: 60,
                current_minute: 61,
                clock_events: vec![
                    GameEvent::ClockAdvanced { minutes: 1 },
                    enter("test.scene.b", "test.scene.c"),
                ],
            },
            GameEvent::ClockAdvanced { minutes: 10 },
        ];
        assert_eq!(
            recent_scene_memories(&state, &catalog),
            vec![
                SceneMemory {
                    scene: id("test.scene.c"),
                    last_seen: WorldClock { total_minutes: 71 }
                },
                SceneMemory {
                    scene: id("test.scene.b"),
                    last_seen: WorldClock { total_minutes: 61 }
                },
                SceneMemory {
                    scene: id("test.scene.a"),
                    last_seen: WorldClock { total_minutes: 0 }
                },
            ]
        );
        state
            .event_log
            .insert(1, enter("test.scene.b", "test.scene.a"));
        state
            .event_log
            .insert(2, enter("test.scene.a", "test.scene.b"));
        let memories = recent_scene_memories(&state, &catalog);
        assert_eq!(memories.len(), 3);
        assert_eq!(memories[2].scene, id("test.scene.a"));
        assert_eq!(memories[2].last_seen.total_minutes, 0);
    }

    #[test]
    fn recall_respects_window_feature_and_timeline_boundaries() {
        let (mut state, catalog) = fixture();
        let world = state.world.as_mut().unwrap();
        world.clock.total_minutes = 30 * 1_440;
        state.event_log = vec![
            GameEvent::WorldInstalled {
                world: Box::new(WorldState::new(id("test.location"), true, vec![])),
            },
            enter("test.scene.a", "test.scene.c"),
            GameEvent::ClockAdvanced {
                minutes: 30 * 1_440,
            },
        ];
        assert_eq!(recent_scene_memories(&state, &catalog).len(), 2);
        state.world.as_mut().unwrap().clock.total_minutes += 1;
        state
            .event_log
            .push(GameEvent::ClockAdvanced { minutes: 1 });
        assert_eq!(recent_scene_memories(&state, &catalog).len(), 1);
        state.character.as_mut().unwrap().features.clear();
        assert!(recent_scene_memories(&state, &catalog).is_empty());
        state
            .character
            .as_mut()
            .unwrap()
            .features
            .insert(id("test.feature.recall"));
        state.world = None;
        assert!(recent_scene_memories(&state, &catalog).is_empty());
    }

    #[test]
    fn recall_stops_at_inconsistent_or_replaced_timelines() {
        let (mut state, catalog) = fixture();
        state.world.as_mut().unwrap().clock.total_minutes = 5;
        state.event_log = vec![enter("test.scene.a", "test.scene.b")];
        assert_eq!(recent_scene_memories(&state, &catalog).len(), 1);
        state.event_log = vec![
            enter("test.scene.a", "test.scene.b"),
            GameEvent::WorldInstalled {
                world: Box::new(WorldState::new(id("test.location"), true, vec![])),
            },
        ];
        assert_eq!(recent_scene_memories(&state, &catalog).len(), 1);
        state.event_log = vec![
            enter("test.scene.a", "test.scene.c"),
            GameEvent::ClockAdvanced { minutes: 6 },
        ];
        assert_eq!(recent_scene_memories(&state, &catalog).len(), 1);
    }
}
