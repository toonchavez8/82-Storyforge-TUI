//! Reconstructs recent player knowledge from the saved event timeline.

use std::collections::BTreeSet;

use super::{
    AuraMemory, CipherMemory, ClassMemory, ContentId, ExamMemory, HeardRumorMemory,
    MagicItemMemory, ObservationMemory, PuzzleHintMemory, QuestMemory, QuestMemoryChange,
    RecentMemories, RecipeMemory, RulesetCatalog, SceneMemory, TestimonyMemory, TravelEventMemory,
    scene_recall_days,
};
mod knowledge;
use crate::{GameEvent, GameState, WorldClock};

/// Reconstructs supported memories from the saved timeline.
#[must_use]
pub fn recent_memories(state: &GameState, catalog: &RulesetCatalog) -> RecentMemories {
    recent_trace(state, catalog).map_or_else(RecentMemories::default, |trace| RecentMemories {
        scenes: trace.memories,
        observations: trace.observations,
        auras: trace.auras,
        reports: trace.heard,
        ciphers: trace.ciphers,
        testimonies: trace.testimonies,
        recipes: trace.recipes,
        puzzle_hints: trace.puzzle_hints,
        exams: trace.exams,
        classes: trace.classes,
        quests: trace.quests,
        travel_events: trace.travel_events,
        magic_items: trace.magic_items,
    })
}

/// Reconstructs recent scene visits from the saved event log and world clock.
/// Visits are ordered newest first, with repeated scenes included once.
/// Inconsistent or older incomplete histories stop at the last reliable event.
#[must_use]
pub fn recent_scene_memories(state: &GameState, catalog: &RulesetCatalog) -> Vec<SceneMemory> {
    recent_trace(state, catalog).map_or_else(Vec::new, |trace| trace.memories)
}

/// Reconstructs reports personally heard by the character, newest first.
/// Reports transmitted between other characters remain private.
#[must_use]
pub fn recent_heard_rumors(state: &GameState, catalog: &RulesetCatalog) -> Vec<HeardRumorMemory> {
    recent_trace(state, catalog).map_or_else(Vec::new, |trace| trace.heard)
}

fn recent_trace(state: &GameState, catalog: &RulesetCatalog) -> Option<MemoryTrace> {
    let days = state
        .character
        .as_ref()
        .and_then(|character| scene_recall_days(character, catalog))?;
    let world = state.world.as_ref()?;
    let now = world.clock.total_minutes;
    let mut trace = MemoryTrace {
        cursor: now,
        oldest: now.saturating_sub(u64::from(days) * 1_440),
        scene: state.active_scene.clone(),
        seen: BTreeSet::new(),
        memories: Vec::new(),
        observations: Vec::new(),
        observation_ids: BTreeSet::new(),
        auras: Vec::new(),
        aura_ids: BTreeSet::new(),
        heard: Vec::new(),
        heard_ids: BTreeSet::new(),
        ciphers: Vec::new(),
        cipher_ids: BTreeSet::new(),
        testimonies: Vec::new(),
        testimony_sources: BTreeSet::new(),
        recipes: Vec::new(),
        recipe_ids: BTreeSet::new(),
        puzzle_hints: Vec::new(),
        puzzle_hint_ids: BTreeSet::new(),
        exams: Vec::new(),
        classes: Vec::new(),
        class_ids: BTreeSet::new(),
        quests: Vec::new(),
        quest_ids: BTreeSet::new(),
        objective_ids: BTreeSet::new(),
        exam_ids: BTreeSet::new(),
        travel_events: Vec::new(),
        travel_event_ids: BTreeSet::new(),
        magic_items: Vec::new(),
        magic_item_ids: BTreeSet::new(),
    };
    trace.record();
    trace.walk_back(&state.event_log, state);
    Some(trace)
}

pub(super) struct MemoryTrace {
    pub(super) cursor: u64,
    oldest: u64,
    pub(super) scene: ContentId,
    seen: BTreeSet<ContentId>,
    memories: Vec<SceneMemory>,
    observations: Vec<ObservationMemory>,
    observation_ids: BTreeSet<(ContentId, ContentId)>,
    pub(super) auras: Vec<AuraMemory>,
    pub(super) aura_ids: BTreeSet<(ContentId, ContentId)>,
    heard: Vec<HeardRumorMemory>,
    heard_ids: BTreeSet<(ContentId, ContentId)>,
    ciphers: Vec<CipherMemory>,
    cipher_ids: BTreeSet<ContentId>,
    testimonies: Vec<TestimonyMemory>,
    testimony_sources: BTreeSet<ContentId>,
    recipes: Vec<RecipeMemory>,
    recipe_ids: BTreeSet<ContentId>,
    puzzle_hints: Vec<PuzzleHintMemory>,
    puzzle_hint_ids: BTreeSet<(ContentId, ContentId)>,
    exams: Vec<ExamMemory>,
    classes: Vec<ClassMemory>,
    class_ids: BTreeSet<ContentId>,
    quests: Vec<QuestMemory>,
    quest_ids: BTreeSet<ContentId>,
    objective_ids: BTreeSet<(ContentId, String)>,
    exam_ids: BTreeSet<ContentId>,
    travel_events: Vec<TravelEventMemory>,
    travel_event_ids: BTreeSet<ContentId>,
    magic_items: Vec<MagicItemMemory>,
    magic_item_ids: BTreeSet<ContentId>,
}

fn recorded_class_training(change: &crate::TrainingChange, state: &GameState) -> bool {
    if change.previous.is_some_and(|previous| previous.learned)
        || change.current.learned != change.learned_feature.is_some()
        || change.previous == Some(change.current)
    {
        return false;
    }
    let Some(progress) = state.training.get(&change.subject) else {
        return false;
    };
    let progress_matches = if change.current.learned {
        *progress == change.current
    } else {
        progress.learned || progress.points >= change.current.points
    };
    progress_matches
        && change.learned_feature.as_ref().is_none_or(|feature| {
            state
                .character
                .as_ref()
                .is_some_and(|character| character.features.contains(feature))
        })
}

fn quest_memory_transitions_match(
    quest: &ContentId,
    previous: Option<&crate::QuestProgress>,
    current: &crate::QuestProgress,
    transitions: &[crate::QuestEvent],
) -> bool {
    let mut projected = previous.cloned().unwrap_or_default();
    if transitions.is_empty() {
        return false;
    }
    for transition in transitions {
        match transition {
            crate::QuestEvent::QuestStarted { quest: id }
                if id == quest && projected.state == crate::QuestState::Hidden =>
            {
                projected.state = crate::QuestState::Active;
            }
            crate::QuestEvent::QuestStateChanged {
                quest: id,
                previous,
                current,
            } if id == quest && projected.state == *previous && previous != current => {
                projected.state = *current;
            }
            crate::QuestEvent::ObjectiveStateChanged {
                quest: id,
                objective,
                previous,
                current,
            } if id == quest
                && projected
                    .objectives
                    .get(objective)
                    .copied()
                    .unwrap_or_default()
                    == *previous
                && previous != current =>
            {
                projected.objectives.insert(objective.clone(), *current);
            }
            crate::QuestEvent::QuestRewardApplied {
                quest: id,
                reward_index,
                ..
            } if id == quest && projected.applied_rewards.insert(*reward_index) => {}
            _ => return false,
        }
    }
    projected.state == current.state
        && projected.objectives == current.objectives
        && projected.applied_rewards == current.applied_rewards
}

impl MemoryTrace {
    fn record_observation(&mut self, observation: &crate::VisualObservation) {
        // The event holds the text seen at that moment, including grayscale vision.
        // Never resolve the subject again from current content or reveal an unseen one.
        let Some(subject) = &observation.subject else {
            return;
        };
        if observation.scene != self.scene
            || observation.vision == crate::VisionMode::Unseen
            || subject.name.trim().is_empty()
            || subject.description.trim().is_empty()
            || !self
                .observation_ids
                .insert((observation.scene.clone(), subject.id.clone()))
        {
            return;
        }
        self.observations.push(ObservationMemory {
            observation: observation.clone(),
            observed_at: WorldClock {
                total_minutes: self.cursor,
            },
        });
    }

    fn record_quest(&mut self, event: &crate::QuestSchoolEvent, state: &GameState) {
        let crate::QuestSchoolEvent::ProgressChanged {
            quest,
            previous,
            current,
            transitions,
        } = event
        else {
            return;
        };
        if !state
            .quests
            .get(quest)
            .is_some_and(|progress| progress.state != crate::QuestState::Hidden)
            || !quest_memory_transitions_match(quest, previous.as_ref(), current, transitions)
        {
            return;
        }
        for transition in transitions.iter().rev() {
            let change = match transition {
                crate::QuestEvent::QuestStarted { .. } => self
                    .quest_ids
                    .insert(quest.clone())
                    .then_some(QuestMemoryChange::Quest(crate::QuestState::Active)),
                crate::QuestEvent::QuestStateChanged { current, .. }
                    if *current != crate::QuestState::Hidden =>
                {
                    self.quest_ids
                        .insert(quest.clone())
                        .then_some(QuestMemoryChange::Quest(*current))
                }
                crate::QuestEvent::ObjectiveStateChanged {
                    objective, current, ..
                } if *current != crate::ObjectiveState::Locked => self
                    .objective_ids
                    .insert((quest.clone(), objective.clone()))
                    .then(|| QuestMemoryChange::Objective {
                        id: objective.clone(),
                        state: *current,
                    }),
                _ => None,
            };
            if let Some(change) = change {
                self.quests.push(QuestMemory {
                    quest: quest.clone(),
                    change,
                    learned_at: WorldClock {
                        total_minutes: self.cursor,
                    },
                });
            }
        }
    }

    fn record_class(&mut self, event: &crate::QuestSchoolEvent, state: &GameState) -> bool {
        let crate::QuestSchoolEvent::ClassChanged {
            session,
            previous,
            current,
            scene_and_clock_events,
            source_event,
            points,
            training,
        } = event
        else {
            return true;
        };
        if !matches!(
            current.status,
            crate::ClassStatus::Attended | crate::ClassStatus::Late
        ) {
            return scene_and_clock_events.is_empty();
        }
        let completed_at = self.cursor;
        let valid = previous.is_some_and(|progress| progress.status == crate::ClassStatus::Invited)
            && state.class_sessions.get(session) == Some(current)
            && matches!(scene_and_clock_events.as_slice(), [GameEvent::SceneEntered { .. }, GameEvent::ClockAdvanced { minutes }, ..] if current.at_minute.checked_add(u64::from(*minutes)) == Some(completed_at));
        if !valid {
            return false;
        }
        let complete = self.walk_back(scene_and_clock_events, state);
        if (complete && self.cursor == current.at_minute || !complete && self.cursor < self.oldest)
            && self.class_ids.insert(session.clone())
        {
            self.classes.push(ClassMemory {
                session: session.clone(),
                status: current.status,
                completed_at: WorldClock {
                    total_minutes: completed_at,
                },
                points: {
                    let mut recorded = state
                        .cohort_points
                        .iter()
                        .filter(|entry| {
                            *source_event != 0
                                && entry.source_event == *source_event
                                && entry.source_session == *session
                                && entry.day == current.at_minute / 1_440 + 1
                        })
                        .collect::<Vec<_>>();
                    points
                        .iter()
                        .filter_map(|point| {
                            let index = recorded.iter().position(|entry| **entry == *point)?;
                            Some(recorded.remove(index).clone())
                        })
                        .collect()
                },
                training: training
                    .iter()
                    .filter(|change| recorded_class_training(change, state))
                    .cloned()
                    .collect(),
            });
        }
        complete && self.cursor == current.at_minute
    }

    fn walk_back(&mut self, events: &[GameEvent], state: &GameState) -> bool {
        for (index, event) in events.iter().enumerate().rev() {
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
                GameEvent::QuestSchool(event) => {
                    self.record_quest(event, state);
                    if !self.record_class(event, state) {
                        return false;
                    }
                }
                GameEvent::MagicAuraInspected { .. } => self.record_aura(events, index),
                GameEvent::PuzzleChanged(transition) => self.record_puzzle_hint(transition, state),
                GameEvent::ExamChanged(transition) => self.record_exam(transition, state),
                GameEvent::TravelEventTriggered { event, .. } => self.record_travel_event(event),
                GameEvent::MagicItemIdentified {
                    item, definition, ..
                } => {
                    self.record_magic_item(*item, definition.as_ref(), state);
                }
                GameEvent::RitualCastingTimeElapsed {
                    previous_minute,
                    current_minute,
                    clock_events,
                    ..
                } => {
                    if self.cursor != *current_minute
                        || !self.walk_back(clock_events, state)
                        || self.cursor != *previous_minute
                    {
                        return false;
                    }
                }
                // A newly installed world starts a separate timeline.
                GameEvent::WorldInstalled { .. } => return false,
                _ => self.record_received(
                    event,
                    state,
                    index.checked_sub(1).and_then(|i| events.get(i)),
                ),
            }
        }
        true
    }
}
