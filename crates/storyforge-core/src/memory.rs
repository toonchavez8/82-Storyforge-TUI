use std::collections::BTreeSet;

mod aura;

pub use aura::AuraMemory;

use crate::{
    AtomicEffect, CharacterAggregate, ContentId, GameEvent, GameState, RulesetCatalog,
    SecretJournalEntry, WorldClock,
};

/// The most recent time a scene was observed within a feature's recall window.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SceneMemory {
    /// Scene whose narrative can be recalled.
    pub scene: ContentId,
    /// Last time the character was present in the scene.
    pub last_seen: WorldClock,
}

/// A visual detail the character actually saw, using the description visible at the time.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ObservationMemory {
    /// The original observation, including its lighting and visible description.
    pub observation: crate::VisualObservation,
    /// Time the character saw the subject.
    pub observed_at: WorldClock,
}

/// A report the player personally heard within the recall window.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HeardRumorMemory {
    /// Report identifier.
    pub rumor: ContentId,
    /// The version actually heard.
    pub variant: ContentId,
    /// Character who shared the report.
    pub speaker: ContentId,
    /// Time the player heard it.
    pub last_heard: WorldClock,
}

/// A cipher message the character personally deciphered or learned.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CipherMemory {
    /// Inscription whose message was learned.
    pub cipher: ContentId,
    /// Player-facing inscription title.
    pub title: String,
    /// The readable message.
    pub text: String,
    /// Time the character learned the message.
    pub learned_at: WorldClock,
}

/// Testimony personally recorded during an investigation within the recall window.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TestimonyMemory {
    /// The account actually received, including its confidence.
    pub entry: SecretJournalEntry,
    /// Time the character received the account.
    pub learned_at: WorldClock,
}

/// A recipe personally learned through an authored game event.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecipeMemory {
    /// Recipe whose instructions were learned.
    pub recipe: ContentId,
    /// Time the character learned the recipe.
    pub learned_at: WorldClock,
}

/// A puzzle hint the character personally revealed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PuzzleHintMemory {
    /// Puzzle that provided the hint.
    pub puzzle: ContentId,
    /// Revealed hint within the puzzle.
    pub hint: ContentId,
    /// Time the hint was revealed.
    pub learned_at: WorldClock,
}

/// A final exam result personally received by the character.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExamMemory {
    /// Exam that supplied the assessment.
    pub exam: ContentId,
    /// Preparation selected for the attempt.
    pub preparation: ContentId,
    /// Result and score as recorded when the exam was taken.
    pub result: crate::ExamResult,
    /// Time the character received the result.
    pub learned_at: WorldClock,
}

/// A class the player attended within the recall window.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClassMemory {
    /// Scheduled class session.
    pub session: ContentId,
    /// Whether the player attended on time or late.
    pub status: crate::ClassStatus,
    /// Time the class ended.
    pub completed_at: WorldClock,
    /// Cohort point entries attributed to this class attendance.
    pub points: Vec<crate::PointEntry>,
    /// Training progress recorded when the player attended this class.
    pub training: Vec<crate::TrainingChange>,
}

/// A quest or objective update made visible in the player's journal.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QuestMemory {
    /// Quest that supplied the update.
    pub quest: ContentId,
    /// Visible state recorded at the time of the update.
    pub change: QuestMemoryChange,
    /// Time the update became available in the journal.
    pub learned_at: WorldClock,
}

/// A player-facing quest journal change.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum QuestMemoryChange {
    /// The quest became visible or reached this state.
    Quest(crate::QuestState),
    /// An objective reached a visible state.
    Objective {
        /// Stable objective ID within the quest.
        id: String,
        /// State recorded in the journal.
        state: crate::ObjectiveState,
    },
}

/// A travel event personally encountered within the recall window.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TravelEventMemory {
    /// Stable identity of the event.
    pub event: ContentId,
    /// Title shown when the event occurred.
    pub title: String,
    /// Description shown when the event occurred.
    pub description: String,
    /// Time the character encountered the event.
    pub observed_at: WorldClock,
}

/// A magic item definition personally identified by the character.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MagicItemMemory {
    /// Definition whose properties were revealed.
    pub definition: ContentId,
    /// Time the character identified the item.
    pub identified_at: WorldClock,
}

/// Recent information available to the character's recall feature.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RecentMemories {
    /// Visited scenes, newest first.
    pub scenes: Vec<SceneMemory>,
    /// Visible subjects personally observed, newest first.
    pub observations: Vec<ObservationMemory>,
    /// Visible magic auras personally inspected, newest first.
    pub auras: Vec<AuraMemory>,
    /// Reports personally heard, newest first.
    pub reports: Vec<HeardRumorMemory>,
    /// Cipher messages personally learned, newest first.
    pub ciphers: Vec<CipherMemory>,
    /// Investigation accounts personally received, newest first.
    pub testimonies: Vec<TestimonyMemory>,
    /// Recipes personally learned, newest first.
    pub recipes: Vec<RecipeMemory>,
    /// Puzzle hints personally revealed, newest first.
    pub puzzle_hints: Vec<PuzzleHintMemory>,
    /// Final exam results personally received, newest first.
    pub exams: Vec<ExamMemory>,
    /// Classes personally attended, newest first.
    pub classes: Vec<ClassMemory>,
    /// Quest journal updates, newest first.
    pub quests: Vec<QuestMemory>,
    /// Travel events personally encountered, newest first.
    pub travel_events: Vec<TravelEventMemory>,
    /// Magic items personally identified, newest first.
    pub magic_items: Vec<MagicItemMemory>,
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

struct MemoryTrace {
    cursor: u64,
    oldest: u64,
    scene: ContentId,
    seen: BTreeSet<ContentId>,
    memories: Vec<SceneMemory>,
    observations: Vec<ObservationMemory>,
    observation_ids: BTreeSet<(ContentId, ContentId)>,
    auras: Vec<AuraMemory>,
    aura_ids: BTreeSet<(ContentId, ContentId)>,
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

    fn record_magic_item(
        &mut self,
        item: crate::ItemInstanceId,
        definition: Option<&ContentId>,
        state: &GameState,
    ) {
        if !state.identified_magic_items.contains(&item) {
            return;
        }
        let carried = state
            .inventory
            .unique_items()
            .get(&item)
            .map(|item| &item.definition_id);
        if definition
            .zip(carried)
            .is_some_and(|(recorded, actual)| recorded != actual)
        {
            return;
        }
        let Some(definition) = definition.or(carried) else {
            return;
        };
        if self.magic_item_ids.insert(definition.clone()) {
            self.magic_items.push(MagicItemMemory {
                definition: definition.clone(),
                identified_at: WorldClock {
                    total_minutes: self.cursor,
                },
            });
        }
    }

    fn record_exam(&mut self, transition: &crate::ExamTransition, state: &GameState) {
        let exam = transition.command.exam();
        let Some(result) = &transition.current.result else {
            return;
        };
        if matches!(
            transition.command,
            crate::ExamCommand::Take { .. } | crate::ExamCommand::TakeWithForesight { .. }
        ) && transition
            .previous
            .as_ref()
            .is_some_and(|previous| previous.result.is_none())
            && state.exams.get(exam) == Some(&transition.current)
            && self.exam_ids.insert(exam.clone())
        {
            self.exams.push(ExamMemory {
                exam: exam.clone(),
                preparation: transition.current.preparation.clone(),
                result: result.clone(),
                learned_at: WorldClock {
                    total_minutes: self.cursor,
                },
            });
        }
    }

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

    fn record_travel_event(&mut self, event: &crate::TravelEventSetup) {
        if self.travel_event_ids.insert(event.id.clone()) {
            self.travel_events.push(TravelEventMemory {
                event: event.id.clone(),
                title: event.title.clone(),
                description: event.description.clone(),
                observed_at: WorldClock {
                    total_minutes: self.cursor,
                },
            });
        }
    }

    fn record_cipher(&mut self, cipher: &ContentId, state: &GameState) {
        let Some(found) = state.discovered_ciphers.get(cipher) else {
            return;
        };
        let Some(text) = found.readable_text() else {
            return;
        };
        if self.cipher_ids.insert(cipher.clone()) {
            self.ciphers.push(CipherMemory {
                cipher: cipher.clone(),
                title: found.title().to_owned(),
                text: text.to_owned(),
                learned_at: WorldClock {
                    total_minutes: self.cursor,
                },
            });
        }
    }

    fn record_puzzle_hint(&mut self, transition: &crate::PuzzleTransition, state: &GameState) {
        if let crate::PuzzleCommand::Hint { puzzle, hint } = &transition.command
            && transition.current.revealed_hints.contains(hint)
            && transition
                .previous
                .as_ref()
                .is_none_or(|previous| !previous.revealed_hints.contains(hint))
            && state
                .puzzles
                .get(puzzle)
                .is_some_and(|progress| progress.revealed_hints.contains(hint))
            && self.puzzle_hint_ids.insert((puzzle.clone(), hint.clone()))
        {
            self.puzzle_hints.push(PuzzleHintMemory {
                puzzle: puzzle.clone(),
                hint: hint.clone(),
                learned_at: WorldClock {
                    total_minutes: self.cursor,
                },
            });
        }
    }

    // Only events that deliver information to the player belong in recall.
    fn record_received(
        &mut self,
        event: &GameEvent,
        state: &GameState,
        previous: Option<&GameEvent>,
    ) {
        match event {
            GameEvent::CipherAccessGranted { cipher, .. }
            | GameEvent::CipherSpellCast { cipher, .. }
            | GameEvent::CipherDeciphered {
                cipher,
                success: true,
                ..
            } => {
                self.record_cipher(cipher, state);
            }
            GameEvent::Secret(event) => {
                if let Some(entry) = &event.entry
                    && entry.source == event.source
                    && self.testimony_sources.insert(entry.source.clone())
                {
                    self.testimonies.push(TestimonyMemory {
                        entry: entry.clone(),
                        learned_at: WorldClock {
                            total_minutes: self.cursor,
                        },
                    });
                }
            }
            GameEvent::RecipeLearned { recipe } => {
                if self.recipe_ids.insert(recipe.clone()) {
                    self.recipes.push(RecipeMemory {
                        recipe: recipe.clone(),
                        learned_at: WorldClock {
                            total_minutes: self.cursor,
                        },
                    });
                }
            }
            GameEvent::VisualObservationResolved { observation }
                if matches!(previous, Some(GameEvent::SceneChoiceResolved { .. })) =>
            {
                self.record_observation(observation);
            }
            GameEvent::LivingWorld(crate::simulation::LivingWorldEvent::Rumor(event)) => {
                if let crate::simulation::RumorEvent::Heard { actor, knowledge } = event.as_ref()
                    && self
                        .heard_ids
                        .insert((knowledge.rumor.clone(), knowledge.variant.clone()))
                {
                    self.heard.push(HeardRumorMemory {
                        rumor: knowledge.rumor.clone(),
                        variant: knowledge.variant.clone(),
                        speaker: actor.clone(),
                        last_heard: WorldClock {
                            total_minutes: self.cursor,
                        },
                    });
                }
            }
            _ => {}
        }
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
    fn recall_keeps_only_the_latest_visible_observation_in_the_window() {
        let (mut state, catalog) = fixture();
        let observation =
            |scene: &str, vision, description: &str| GameEvent::VisualObservationResolved {
                observation: Box::new(crate::VisualObservation {
                    scene: id(scene),
                    light: crate::AmbientLight::Darkness,
                    distance_feet: 10,
                    vision,
                    subject: Some(crate::SeenSubject {
                        id: id("test.subject.marker"),
                        name: "Marker".into(),
                        description: description.into(),
                    }),
                }),
            };
        let choice = || GameEvent::SceneChoiceResolved {
            choice_id: "look".into(),
        };
        state.world.as_mut().unwrap().clock.total_minutes = 21;
        state.event_log = vec![
            choice(),
            observation(
                "test.scene.c",
                crate::VisionMode::Darkvision,
                "A gray star.",
            ),
            GameEvent::ClockAdvanced { minutes: 20 },
            choice(),
            observation("test.scene.c", crate::VisionMode::Bright, "A blue star."),
            GameEvent::ClockAdvanced { minutes: 1 },
            choice(),
            observation("test.scene.c", crate::VisionMode::Unseen, "Hidden detail."),
            choice(),
            observation(
                "test.scene.other",
                crate::VisionMode::Bright,
                "Other scene.",
            ),
            observation(
                "test.scene.c",
                crate::VisionMode::Bright,
                "Unattributed detail.",
            ),
        ];
        let memories = recent_memories(&state, &catalog).observations;
        assert_eq!(memories.len(), 1);
        assert_eq!(memories[0].observed_at.total_minutes, 20);
        assert_eq!(
            memories[0]
                .observation
                .subject
                .as_ref()
                .unwrap()
                .description,
            "A blue star."
        );
        let saved: GameState = ron::from_str(&ron::to_string(&state).unwrap()).unwrap();
        assert_eq!(recent_memories(&saved, &catalog).observations, memories);

        state.character.as_mut().unwrap().features.clear();
        assert!(recent_memories(&state, &catalog).observations.is_empty());
        state
            .character
            .as_mut()
            .unwrap()
            .features
            .insert(id("test.feature.recall"));
        state.world.as_mut().unwrap().clock.total_minutes += 30 * 1_440;
        state.event_log.push(GameEvent::ClockAdvanced {
            minutes: 30 * 1_440,
        });
        assert!(recent_memories(&state, &catalog).observations.is_empty());
    }

    fn install_training_memory_fixture(state: &mut GameState) -> Vec<crate::TrainingChange> {
        let subject = id("test.training.metamorphosis");
        let feature = id("test.feature.metamorphosis");
        let progress = crate::TrainingProgress {
            points: 2,
            learned: true,
        };
        state.training.insert(subject.clone(), progress);
        state
            .character
            .as_mut()
            .unwrap()
            .features
            .insert(feature.clone());
        vec![crate::TrainingChange {
            subject,
            previous: Some(crate::TrainingProgress {
                points: 3,
                learned: false,
            }),
            current: progress,
            learned_feature: Some(feature),
        }]
    }

    #[test]
    fn recall_tracks_visible_quest_updates_within_the_window() {
        let (mut state, catalog) = fixture();
        let quest = id("test.quest.notes");
        let current = crate::QuestProgress {
            state: crate::QuestState::Completed,
            objectives: [("notes".to_owned(), crate::ObjectiveState::Completed)].into(),
            ..crate::QuestProgress::default()
        };
        let transitions = vec![
            crate::QuestEvent::QuestStarted {
                quest: quest.clone(),
            },
            crate::QuestEvent::ObjectiveStateChanged {
                quest: quest.clone(),
                objective: "notes".into(),
                previous: crate::ObjectiveState::Locked,
                current: crate::ObjectiveState::Active,
            },
            crate::QuestEvent::ObjectiveStateChanged {
                quest: quest.clone(),
                objective: "notes".into(),
                previous: crate::ObjectiveState::Active,
                current: crate::ObjectiveState::Completed,
            },
            crate::QuestEvent::QuestStateChanged {
                quest: quest.clone(),
                previous: crate::QuestState::Active,
                current: crate::QuestState::Completed,
            },
        ];
        state.quests.insert(quest.clone(), current.clone());
        let update = |transitions| {
            GameEvent::QuestSchool(Box::new(crate::QuestSchoolEvent::ProgressChanged {
                quest: quest.clone(),
                previous: None,
                current: current.clone(),
                transitions,
            }))
        };
        let mut forged = transitions.clone();
        forged[0] = crate::QuestEvent::QuestStarted {
            quest: id("test.quest.other"),
        };
        state.world.as_mut().unwrap().clock.total_minutes = 30 * 1_440 + 10;
        state.event_log = vec![
            GameEvent::ClockAdvanced { minutes: 10 },
            update(transitions),
            update(forged),
            GameEvent::ClockAdvanced {
                minutes: 30 * 1_440,
            },
        ];
        let expected = vec![
            QuestMemory {
                quest: quest.clone(),
                change: QuestMemoryChange::Quest(crate::QuestState::Completed),
                learned_at: WorldClock { total_minutes: 10 },
            },
            QuestMemory {
                quest,
                change: QuestMemoryChange::Objective {
                    id: "notes".into(),
                    state: crate::ObjectiveState::Completed,
                },
                learned_at: WorldClock { total_minutes: 10 },
            },
        ];
        assert_eq!(recent_memories(&state, &catalog).quests, expected);
        let restored: GameState = ron::from_str(&ron::to_string(&state).unwrap()).unwrap();
        assert_eq!(recent_memories(&restored, &catalog).quests, expected);
        let mut without_feature = state.clone();
        without_feature.character.as_mut().unwrap().features.clear();
        assert!(
            recent_memories(&without_feature, &catalog)
                .quests
                .is_empty()
        );
        state.world.as_mut().unwrap().clock.total_minutes += 1;
        state
            .event_log
            .push(GameEvent::ClockAdvanced { minutes: 1 });
        assert!(recent_memories(&state, &catalog).quests.is_empty());
    }

    fn assert_class_memory_point_provenance(state: &GameState, catalog: &RulesetCatalog) {
        let mut missing_points = state.clone();
        missing_points.cohort_points.clear();
        assert!(
            recent_memories(&missing_points, catalog).classes[0]
                .points
                .is_empty()
        );
        let mut forged_points = state.clone();
        if let GameEvent::QuestSchool(event) = &mut forged_points.event_log[1]
            && let crate::QuestSchoolEvent::ClassChanged { points, .. } = event.as_mut()
        {
            points.push(points[0].clone());
            points[0].reason = "Unrecorded reason".into();
        }
        assert_eq!(
            recent_memories(&forged_points, catalog).classes[0].points,
            state.cohort_points
        );
    }

    fn assert_class_memory_recorded_state(state: &GameState, catalog: &RulesetCatalog) {
        let mut inconsistent = state.clone();
        inconsistent.class_sessions.clear();
        assert!(recent_memories(&inconsistent, catalog).classes.is_empty());
        assert_class_memory_point_provenance(state, catalog);
        let mut forged = state.clone();
        if let GameEvent::QuestSchool(event) = &mut forged.event_log[1]
            && let crate::QuestSchoolEvent::ClassChanged { training, .. } = event.as_mut()
        {
            training[0].learned_feature = Some(id("test.feature.unlearned"));
        }
        assert!(
            recent_memories(&forged, catalog).classes[0]
                .training
                .is_empty()
        );
    }

    #[test]
    fn recall_remembers_attended_classes_and_rewinds_nested_clock() {
        let (mut state, catalog) = fixture();
        let session = id("test.class.lesson");
        let current = crate::ClassProgress {
            status: crate::ClassStatus::Attended,
            at_minute: 10,
        };
        let training = install_training_memory_fixture(&mut state);
        let event = |status, previous, nested| {
            GameEvent::QuestSchool(Box::new(crate::QuestSchoolEvent::ClassChanged {
                session: session.clone(),
                previous,
                current: crate::ClassProgress {
                    status,
                    at_minute: 10,
                },
                scene_and_clock_events: nested,
                source_event: 0,
                points: vec![],
                training: training.clone(),
            }))
        };
        state.active_scene = id("test.scene.b");
        state.class_sessions.insert(session.clone(), current);
        state.world.as_mut().unwrap().clock.total_minutes = 30 * 1_440 + 41;
        let point = crate::PointEntry {
            cohort: id("test.cohort.river"),
            amount: 3,
            reason: "Attended lesson".into(),
            source_event: 2,
            source_session: session.clone(),
            day: 1,
        };
        let mut attended = event(
            crate::ClassStatus::Attended,
            Some(crate::ClassProgress {
                status: crate::ClassStatus::Invited,
                at_minute: 10,
            }),
            vec![
                enter("test.scene.c", "test.scene.b"),
                GameEvent::ClockAdvanced { minutes: 30 },
            ],
        );
        if let GameEvent::QuestSchool(event) = &mut attended
            && let crate::QuestSchoolEvent::ClassChanged {
                source_event,
                points,
                ..
            } = event.as_mut()
        {
            *source_event = point.source_event;
            points.push(point.clone());
        }
        state.cohort_points.push(point.clone());
        state.event_log = vec![
            GameEvent::ClockAdvanced { minutes: 10 },
            attended,
            GameEvent::ClockAdvanced { minutes: 1 },
            GameEvent::ClockAdvanced {
                minutes: 30 * 1_440,
            },
        ];
        let expected = vec![ClassMemory {
            session: session.clone(),
            status: crate::ClassStatus::Attended,
            completed_at: WorldClock { total_minutes: 40 },
            points: vec![point],
            training: training.clone(),
        }];
        assert!(recent_memories(&state, &catalog).classes.is_empty());
        state.world.as_mut().unwrap().clock.total_minutes -= 1;
        state.event_log.remove(2);
        assert_eq!(recent_memories(&state, &catalog).classes, expected);
        let restored: GameState = ron::from_str(&ron::to_string(&state).unwrap()).unwrap();
        assert_eq!(recent_memories(&restored, &catalog).classes, expected);
        let mut without_feature = state.clone();
        without_feature.character.as_mut().unwrap().features.clear();
        assert!(
            recent_memories(&without_feature, &catalog)
                .classes
                .is_empty()
        );
        assert_class_memory_recorded_state(&state, &catalog);
        let mut skipped = state.clone();
        skipped.event_log[1] = event(
            crate::ClassStatus::Skipped,
            Some(crate::ClassProgress {
                status: crate::ClassStatus::Invited,
                at_minute: 10,
            }),
            vec![],
        );
        assert!(recent_memories(&skipped, &catalog).classes.is_empty());
    }

    #[test]
    fn recall_remembers_only_encountered_travel_events_within_the_window() {
        let (mut state, catalog) = fixture();
        let event = |name: &str, title: &str| crate::TravelEventSetup {
            id: id(name),
            title: title.into(),
            description: format!("{title} description"),
            flag_key: None,
            flag_value: None,
            target_scene: None,
        };
        let unseen = event("test.event.unseen", "Unseen");
        let journey = crate::JourneyState {
            setup: crate::JourneySetup {
                route_id: id("test.route"),
                from: id("test.start"),
                to: id("test.end"),
                distance: 1,
                event_slots: vec![vec![unseen.clone()]],
                destination_can_rest: true,
                difficult_terrain: false,
            },
            pace: crate::TravelPace::Normal,
            minutes_per_segment: None,
            progress: 0,
            planned_events: vec![Some(unseen)],
            triggered_events: BTreeSet::new(),
        };
        state.world.as_mut().unwrap().clock.total_minutes = 71;
        state.event_log = vec![
            GameEvent::JourneyStarted {
                journey: Box::new(journey),
            },
            GameEvent::ClockAdvanced { minutes: 60 },
            GameEvent::TravelEventTriggered {
                segment: 0,
                event: event("test.event.letter", "Earlier"),
            },
            GameEvent::ClockAdvanced { minutes: 1 },
            GameEvent::TravelEventTriggered {
                segment: 0,
                event: event("test.event.letter", "Latest"),
            },
            GameEvent::ClockAdvanced { minutes: 10 },
        ];
        let memories = recent_memories(&state, &catalog).travel_events;
        assert_eq!(
            memories,
            vec![TravelEventMemory {
                event: id("test.event.letter"),
                title: "Latest".into(),
                description: "Latest description".into(),
                observed_at: WorldClock { total_minutes: 61 },
            }]
        );
        let saved: GameState = ron::from_str(&ron::to_string(&state).unwrap()).unwrap();
        assert_eq!(recent_memories(&saved, &catalog).travel_events, memories);
        let mut without_feature = state.clone();
        without_feature.character.as_mut().unwrap().features.clear();
        assert!(
            recent_memories(&without_feature, &catalog)
                .travel_events
                .is_empty()
        );
        state.world.as_mut().unwrap().clock.total_minutes += 30 * 1_440;
        state.event_log.push(GameEvent::ClockAdvanced {
            minutes: 30 * 1_440,
        });
        assert!(recent_memories(&state, &catalog).travel_events.is_empty());
        state.character.as_mut().unwrap().features.clear();
        assert!(recent_memories(&state, &catalog).travel_events.is_empty());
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

    #[test]
    fn recall_uses_the_time_the_player_heard_a_report() {
        use crate::simulation::{LivingWorldEvent, RumorConfidence, RumorEvent, RumorKnowledge};

        let (mut state, catalog) = fixture();
        state.world.as_mut().unwrap().clock.total_minutes = 30 * 1_440 + 10;
        let knowledge = RumorKnowledge {
            rumor: id("test.rumor.bell"),
            variant: id("test.variant.bell"),
            heard_from: None,
            heard_at: 1,
            confidence: RumorConfidence::Heard,
            repetitions: 0,
        };
        let heard = || {
            GameEvent::LivingWorld(LivingWorldEvent::Rumor(Box::new(RumorEvent::Heard {
                actor: id("test.actor.iren"),
                knowledge: knowledge.clone(),
            })))
        };
        let private =
            GameEvent::LivingWorld(LivingWorldEvent::Rumor(Box::new(RumorEvent::Seeded {
                actor: id("test.actor.iren"),
                knowledge: knowledge.clone(),
            })));
        state.event_log = vec![
            private,
            heard(),
            GameEvent::ClockAdvanced { minutes: 10 },
            heard(),
            GameEvent::ClockAdvanced {
                minutes: 30 * 1_440,
            },
        ];
        let memories = recent_heard_rumors(&state, &catalog);
        assert_eq!(memories.len(), 1);
        assert_eq!(memories[0].last_heard.total_minutes, 10);
        assert_eq!(memories[0].speaker, id("test.actor.iren"));
        state.world.as_mut().unwrap().clock.total_minutes += 1;
        state
            .event_log
            .push(GameEvent::ClockAdvanced { minutes: 1 });
        assert!(recent_heard_rumors(&state, &catalog).is_empty());
        state.character.as_mut().unwrap().features.clear();
        assert!(recent_heard_rumors(&state, &catalog).is_empty());
    }

    #[test]
    fn recall_includes_only_deciphered_messages_within_the_window() {
        let (mut state, catalog) = fixture();
        let make_cipher = |name: &str| crate::CipherDefinition {
            id: id(name),
            title: name.into(),
            author: "Iren".into(),
            plaintext: "Find the key".into(),
            ability: id("test.ability.intelligence"),
            author_intelligence: 14,
            author_proficiency: 2,
            reveal_spell: None,
        };
        for (name, access) in [
            ("test.cipher.old", Some(crate::CipherAccess::Taught)),
            ("test.cipher.recent", Some(crate::CipherAccess::Magic)),
            ("test.cipher.unread", None),
        ] {
            let mut cipher = crate::DiscoveredCipher::new(make_cipher(name));
            if let Some(access) = access {
                cipher.grant(access);
            }
            state.discovered_ciphers.insert(id(name), cipher);
        }
        state.world.as_mut().unwrap().clock.total_minutes = 30 * 1_440 + 10;
        state.event_log = vec![
            GameEvent::CipherAccessGranted {
                cipher: id("test.cipher.old"),
                method: crate::CipherAccess::Taught,
            },
            GameEvent::ClockAdvanced { minutes: 10 },
            GameEvent::CipherSpellCast {
                cipher: id("test.cipher.recent"),
                magic_events: vec![],
            },
            GameEvent::CipherAccessGranted {
                cipher: id("test.cipher.unread"),
                method: crate::CipherAccess::Taught,
            },
            GameEvent::ClockAdvanced {
                minutes: 30 * 1_440,
            },
        ];
        let memories = recent_memories(&state, &catalog).ciphers;
        assert_eq!(memories.len(), 1);
        assert_eq!(memories[0].cipher, id("test.cipher.recent"));
        assert_eq!(memories[0].learned_at.total_minutes, 10);
        assert_eq!(memories[0].text, "Find the key");
        let restored: GameState = ron::from_str(&ron::to_string(&state).unwrap()).unwrap();
        assert_eq!(recent_memories(&restored, &catalog).ciphers, memories);
        state.world.as_mut().unwrap().clock.total_minutes += 1;
        state
            .event_log
            .push(GameEvent::ClockAdvanced { minutes: 1 });
        assert!(recent_memories(&state, &catalog).ciphers.is_empty());
        state.character.as_mut().unwrap().features.clear();
        assert!(recent_memories(&state, &catalog).ciphers.is_empty());
    }

    #[test]
    fn recall_includes_only_received_testimony_with_its_original_confidence() {
        let (mut state, catalog) = fixture();
        let account = |source: &str, confidence| SecretJournalEntry {
            secret: id("test.secret.route"),
            source: id(source),
            actor: id("test.actor.iren"),
            knowledge: crate::SecretKnowledge::Suspects,
            confidence,
            testimony: "The route may close after dusk.".into(),
        };
        let event = |entry: SecretJournalEntry, success| {
            GameEvent::Secret(Box::new(crate::SecretEvent {
                source: entry.source.clone(),
                roll: None,
                foresight_index: None,
                success,
                entry: Some(entry),
            }))
        };
        let old = account("test.source.old", crate::SecretConfidence::Partial);
        let recent = account("test.source.recent", crate::SecretConfidence::Rumor);
        state.world.as_mut().unwrap().clock.total_minutes = 30 * 1_440 + 10;
        state.event_log = vec![
            event(old, true),
            GameEvent::ClockAdvanced { minutes: 10 },
            event(recent.clone(), false),
            event(recent.clone(), false),
            GameEvent::Secret(Box::new(crate::SecretEvent {
                source: id("test.source.silent"),
                roll: None,
                foresight_index: None,
                success: false,
                entry: None,
            })),
            GameEvent::ClockAdvanced {
                minutes: 30 * 1_440,
            },
        ];
        let expected = vec![TestimonyMemory {
            entry: recent,
            learned_at: WorldClock { total_minutes: 10 },
        }];
        assert_eq!(recent_memories(&state, &catalog).testimonies, expected);
        let restored: GameState = ron::from_str(&ron::to_string(&state).unwrap()).unwrap();
        assert_eq!(recent_memories(&restored, &catalog).testimonies, expected);
        state.world.as_mut().unwrap().clock.total_minutes += 1;
        state
            .event_log
            .push(GameEvent::ClockAdvanced { minutes: 1 });
        assert!(recent_memories(&state, &catalog).testimonies.is_empty());
        state.character.as_mut().unwrap().features.clear();
        assert!(recent_memories(&state, &catalog).testimonies.is_empty());
    }

    #[test]
    fn recall_includes_learned_recipes_within_the_window() {
        let (mut state, catalog) = fixture();
        let learned = |recipe| GameEvent::RecipeLearned { recipe: id(recipe) };
        state.world.as_mut().unwrap().clock.total_minutes = 30 * 1_440 + 10;
        state.event_log = vec![
            learned("test.recipe.old"),
            GameEvent::ClockAdvanced { minutes: 10 },
            learned("test.recipe.tonic"),
            learned("test.recipe.tonic"),
            GameEvent::ClockAdvanced {
                minutes: 30 * 1_440,
            },
        ];
        let expected = vec![RecipeMemory {
            recipe: id("test.recipe.tonic"),
            learned_at: WorldClock { total_minutes: 10 },
        }];
        assert_eq!(recent_memories(&state, &catalog).recipes, expected);
        let restored: GameState = ron::from_str(&ron::to_string(&state).unwrap()).unwrap();
        assert_eq!(recent_memories(&restored, &catalog).recipes, expected);
        let mut without_feature = state.clone();
        without_feature.character.as_mut().unwrap().features.clear();
        assert!(
            recent_memories(&without_feature, &catalog)
                .recipes
                .is_empty()
        );
        state.world.as_mut().unwrap().clock.total_minutes += 1;
        state
            .event_log
            .push(GameEvent::ClockAdvanced { minutes: 1 });
        assert!(recent_memories(&state, &catalog).recipes.is_empty());
    }
    #[test]
    fn recall_includes_only_revealed_puzzle_hints_within_the_window() {
        let (mut state, catalog) = fixture();
        let puzzle = id("test.puzzle");
        let hint = id("test.hint");
        let hidden = id("test.hidden");
        let progress = crate::PuzzleProgress {
            seed: 42,
            solution: vec![id("test.rune")],
            bypassed: BTreeSet::new(),
            revealed_hints: BTreeSet::from([hint.clone()]),
            last_answer: Vec::new(),
            attempts: 0,
            solved: false,
        };
        state.puzzles.insert(puzzle.clone(), progress.clone());
        let transition = |hint: ContentId| {
            let mut current = progress.clone();
            current.revealed_hints.insert(hint.clone());
            GameEvent::PuzzleChanged(Box::new(crate::PuzzleTransition {
                command: crate::PuzzleCommand::Hint {
                    puzzle: puzzle.clone(),
                    hint,
                },
                previous: None,
                current,
                spent: None,
                flag: None,
            }))
        };
        state.world.as_mut().unwrap().clock.total_minutes = 30 * 1_440 + 10;
        state.event_log = vec![
            transition(id("test.old")),
            GameEvent::ClockAdvanced { minutes: 10 },
            transition(hint.clone()),
            transition(hidden),
            transition(hint.clone()),
            GameEvent::ClockAdvanced {
                minutes: 30 * 1_440,
            },
        ];
        let expected = vec![PuzzleHintMemory {
            puzzle,
            hint,
            learned_at: WorldClock { total_minutes: 10 },
        }];
        assert_eq!(recent_memories(&state, &catalog).puzzle_hints, expected);
        let restored: GameState = ron::from_str(&ron::to_string(&state).unwrap()).unwrap();
        assert_eq!(recent_memories(&restored, &catalog).puzzle_hints, expected);
        let mut without_feature = state.clone();
        without_feature.character.as_mut().unwrap().features.clear();
        assert!(
            recent_memories(&without_feature, &catalog)
                .puzzle_hints
                .is_empty()
        );
        state.world.as_mut().unwrap().clock.total_minutes += 1;
        state
            .event_log
            .push(GameEvent::ClockAdvanced { minutes: 1 });
        assert!(recent_memories(&state, &catalog).puzzle_hints.is_empty());
    }

    #[test]
    fn recall_includes_only_received_final_exam_results_within_the_window() {
        let (mut state, catalog) = fixture();
        let exam = id("test.exam");
        let preparation = id("test.preparation");
        let prepared = crate::ExamProgress {
            preparation: preparation.clone(),
            result: None,
        };
        let result = crate::ExamResult {
            assistance: None,
            check: crate::CheckResult {
                ability: crate::Ability::Intelligence,
                dc: 12,
                dice: None,
                roll: 15,
                modifier: 1,
                total: 16,
                success: true,
            },
            score: crate::ExamScore {
                attendance: 1,
                notes: 2,
                preparation: 3,
                check: 4,
                assistance: 0,
                total: 10,
                passed: true,
            },
        };
        let completed = crate::ExamProgress {
            preparation: preparation.clone(),
            result: Some(result.clone()),
        };
        state.exams.insert(exam.clone(), completed.clone());
        let prepare = GameEvent::ExamChanged(Box::new(crate::ExamTransition {
            command: crate::ExamCommand::Prepare {
                exam: exam.clone(),
                option: preparation.clone(),
            },
            previous: None,
            current: prepared.clone(),
            consequence_flag: None,
        }));
        let take = GameEvent::ExamChanged(Box::new(crate::ExamTransition {
            command: crate::ExamCommand::Take {
                exam: exam.clone(),
                assistance: None,
            },
            previous: Some(prepared),
            current: completed,
            consequence_flag: None,
        }));
        state.world.as_mut().unwrap().clock.total_minutes = 30 * 1_440 + 10;
        state.event_log = vec![
            prepare,
            GameEvent::ClockAdvanced { minutes: 10 },
            take.clone(),
            take,
            GameEvent::ClockAdvanced {
                minutes: 30 * 1_440,
            },
        ];
        let expected = vec![ExamMemory {
            exam,
            preparation,
            result,
            learned_at: WorldClock { total_minutes: 10 },
        }];
        assert_eq!(recent_memories(&state, &catalog).exams, expected);
        let restored: GameState = ron::from_str(&ron::to_string(&state).unwrap()).unwrap();
        assert_eq!(recent_memories(&restored, &catalog).exams, expected);
        let mut without_feature = state.clone();
        without_feature.character.as_mut().unwrap().features.clear();
        assert!(recent_memories(&without_feature, &catalog).exams.is_empty());
        let mut replaced = state.clone();
        replaced.exams.clear();
        assert!(recent_memories(&replaced, &catalog).exams.is_empty());
        state.world.as_mut().unwrap().clock.total_minutes += 1;
        state
            .event_log
            .push(GameEvent::ClockAdvanced { minutes: 1 });
        assert!(recent_memories(&state, &catalog).exams.is_empty());
    }

    #[test]
    fn recall_remembers_identified_items_after_removal_and_uses_legacy_carried_items() {
        let (mut state, catalog) = fixture();
        let first = id("test.item.first");
        let second = id("test.item.second");
        let mut rules = crate::InventoryRules::new();
        for definition in [&first, &second] {
            rules
                .insert(
                    definition.clone(),
                    crate::InventoryItemRules {
                        slot_cost: 1,
                        stack_limit: None,
                        quest_item: false,
                        equipment_slot: None,
                        equipment_requirements: vec![],
                        requires_attunement: false,
                        attunement_requirements: vec![],
                        incompatible_equipment_tags: BTreeSet::new(),
                    },
                )
                .unwrap();
        }
        state.inventory = crate::Inventory::new(10);
        let first_id = state
            .inventory
            .add_unique_item(
                first.clone(),
                None,
                crate::ItemQuality::Standard,
                None,
                &rules,
            )
            .unwrap();
        let second_id = state
            .inventory
            .add_unique_item(
                second.clone(),
                None,
                crate::ItemQuality::Standard,
                None,
                &rules,
            )
            .unwrap();
        state
            .inventory
            .remove_unique_item(first_id, &rules)
            .unwrap();
        state.identified_magic_items.extend([first_id, second_id]);
        let identified = |item, definition| GameEvent::MagicItemIdentified {
            item,
            slot_level: 1,
            definition,
        };
        state.world.as_mut().unwrap().clock.total_minutes = 30 * 1_440 + 10;
        state.event_log = vec![
            identified(first_id, Some(first.clone())),
            identified(second_id, Some(first.clone())),
            GameEvent::ClockAdvanced { minutes: 10 },
            identified(second_id, None),
            identified(first_id, Some(first.clone())),
            GameEvent::ClockAdvanced {
                minutes: 30 * 1_440,
            },
        ];
        let expected = vec![
            MagicItemMemory {
                definition: first,
                identified_at: WorldClock { total_minutes: 10 },
            },
            MagicItemMemory {
                definition: second,
                identified_at: WorldClock { total_minutes: 10 },
            },
        ];
        assert_eq!(recent_memories(&state, &catalog).magic_items, expected);
        let restored: GameState = ron::from_str(&ron::to_string(&state).unwrap()).unwrap();
        assert_eq!(recent_memories(&restored, &catalog).magic_items, expected);
        state.identified_magic_items.clear();
        assert!(recent_memories(&state, &catalog).magic_items.is_empty());
        state.identified_magic_items.extend([first_id, second_id]);
        state.world.as_mut().unwrap().clock.total_minutes += 1;
        state
            .event_log
            .push(GameEvent::ClockAdvanced { minutes: 1 });
        assert!(recent_memories(&state, &catalog).magic_items.is_empty());
    }
}
