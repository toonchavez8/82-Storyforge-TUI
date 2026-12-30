#[cfg(test)]
use std::collections::BTreeSet;

mod aura;
mod trace;

pub use trace::{recent_heard_rumors, recent_memories, recent_scene_memories};

pub use aura::AuraMemory;

use crate::{
    AtomicEffect, CharacterAggregate, ContentId, RulesetCatalog, SecretJournalEntry, WorldClock,
};
#[cfg(test)]
use crate::{GameEvent, GameState};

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

/// Creature facts the character learned by studying tracks.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrackStudyMemory {
    /// Facts recorded when the track study completed.
    pub tracks: crate::CreatureTracks,
    /// Time at which the ten-minute study revealed the facts.
    pub learned_at: WorldClock,
}

/// An in-range location the character sensed while tracking a Hunted creature.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HuntedTrackingMemory {
    /// Creature and scene associated with the recorded observation.
    pub tracking: crate::HuntedTracking,
    /// Time the location was sensed.
    pub observed_at: WorldClock,
}

/// An invitation the character received from an authorized residence occupant.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResidenceInvitationMemory {
    /// Residence that granted entry.
    pub residence: ContentId,
    /// Occupant who personally extended the invitation.
    pub occupant: ContentId,
    /// Time the invitation was received.
    pub received_at: WorldClock,
}

/// The latest disguise inspection result personally shown by an observer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DisguiseInspectionMemory {
    /// Active appearance condition the observer inspected.
    pub condition: ContentId,
    /// Stable identity of the observer.
    pub observer: ContentId,
    /// Observer name shown to the player when the inspection happened.
    pub name: String,
    /// Spell save DC used by the observer's Investigation check.
    pub dc: u8,
    /// Recorded Investigation roll and total.
    pub roll: crate::DiceRoll,
    /// Whether the observer recognized the disguise.
    pub recognized: bool,
    /// Time the inspection result was shown.
    pub inspected_at: WorldClock,
}

/// The latest active scene check result for an authored choice.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SceneCheckMemory {
    /// Scene containing the choice that called for the check.
    pub scene: ContentId,
    /// Authored choice identifier within that scene.
    pub choice_id: String,
    /// Ability used by the check.
    pub ability: crate::Ability,
    /// Difficulty class used by the check.
    pub dc: u8,
    /// Selected d20 face retained by the event.
    pub roll: u8,
    /// Modifier applied to the selected d20 face.
    pub modifier: i8,
    /// Final check total recorded by the event.
    pub total: i16,
    /// Whether the check met its difficulty class.
    pub success: bool,
    /// Full roll when it is present in the event log.
    pub dice: Option<crate::DiceRoll>,
    /// Time the choice's check resolved.
    pub completed_at: WorldClock,
}

/// A companion return summary personally read by the character.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CompanionReturnMemory {
    /// Assignment whose return summary was read.
    pub assignment: u64,
    /// Companion who performed the activity.
    pub actor: ContentId,
    /// Activity recorded in the summary.
    pub activity: ContentId,
    /// Whether the activity succeeded.
    pub success: bool,
    /// Optional d20 result recorded for the activity.
    pub roll: Option<u8>,
    /// Time the player acknowledged the return summary.
    pub read_at: WorldClock,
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
    /// Facts revealed by studying creature tracks, newest first.
    pub track_studies: Vec<TrackStudyMemory>,
    /// In-range locations sensed while tracking, newest first.
    pub hunted_tracking: Vec<HuntedTrackingMemory>,
    /// Residence invitations personally received, newest first.
    pub residence_invitations: Vec<ResidenceInvitationMemory>,
    /// Latest observer results for each inspected disguise, newest first.
    pub disguise_inspections: Vec<DisguiseInspectionMemory>,
    /// Latest active check result for each authored scene choice, newest first.
    pub scene_checks: Vec<SceneCheckMemory>,
    /// Companion return summaries the character personally read, newest first.
    pub companion_returns: Vec<CompanionReturnMemory>,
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

    fn deconstruction(recipe: Option<&str>) -> GameEvent {
        GameEvent::PotionDeconstructed(Box::new(crate::PotionDeconstructionResolution {
            item: crate::ItemInstance {
                instance_id: crate::ItemInstanceId(1),
                definition_id: id("test.item.finished-potion"),
                charges: None,
                quality: crate::ItemQuality::Standard,
                custom_name: None,
            },
            slot_level: 1,
            check: crate::CraftingCheckResult {
                ability: crate::Ability::Intelligence,
                skill: None,
                dc: 10,
                dice: crate::DiceRoll {
                    request: crate::DiceRollRequest {
                        label: "Potion analysis".to_owned(),
                        dice: vec![crate::DiceGroup {
                            count: 1,
                            sides: 20,
                        }],
                        modifier: 0,
                        mode: crate::RollMode::Normal,
                        drop_lowest: 0,
                        drop_highest: 0,
                        d20_floor: None,
                    },
                    dice: vec![crate::RolledDie {
                        sides: 20,
                        value: 12,
                        kept: true,
                    }],
                    total: 12,
                },
                foresight_index: None,
                modifier: 0,
                total: 12,
            },
            learned_recipe: recipe.map(id),
        }))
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
    fn recall_includes_only_known_recipes_learned_from_deconstruction() {
        let (mut state, catalog) = fixture();
        let recipe = id("test.recipe.tonic");
        state.known_recipes = BTreeSet::from([id("test.recipe.old"), recipe.clone()]);
        state.world.as_mut().unwrap().clock.total_minutes = 30 * 1_440 + 10;
        state.event_log = vec![
            deconstruction(Some("test.recipe.old")),
            GameEvent::ClockAdvanced { minutes: 10 },
            deconstruction(Some("test.recipe.tonic")),
            GameEvent::RecipeLearned {
                recipe: recipe.clone(),
            },
            deconstruction(Some("test.recipe.tonic")),
            deconstruction(Some("test.recipe.unverified")),
            deconstruction(None),
            GameEvent::ClockAdvanced {
                minutes: 30 * 1_440,
            },
        ];
        let expected = vec![RecipeMemory {
            recipe,
            learned_at: WorldClock { total_minutes: 10 },
        }];

        assert_eq!(recent_memories(&state, &catalog).recipes, expected);
        let restored: GameState = ron::from_str(&ron::ser::to_string(&state).unwrap()).unwrap();
        assert_eq!(recent_memories(&restored, &catalog).recipes, expected);

        state.world.as_mut().unwrap().clock.total_minutes += 1;
        state
            .event_log
            .push(GameEvent::ClockAdvanced { minutes: 1 });
        assert!(recent_memories(&state, &catalog).recipes.is_empty());
    }

    fn mooncalf_tracks(speed_feet: u16) -> crate::CreatureTracks {
        crate::CreatureTracks {
            creature: id("test.creature.mooncalf"),
            name: "Mooncalf".to_owned(),
            kind: crate::CreatureTrackKind::Beast,
            size: crate::CreatureSize::Medium,
            speed_feet,
        }
    }

    fn track_study_event(
        tracks: crate::CreatureTracks,
        previous_hunted: Option<ContentId>,
    ) -> GameEvent {
        GameEvent::CreatureTracksStudied {
            tracks: Box::new(tracks),
            previous_hunted,
            mark_hunted: true,
        }
    }

    fn tracking_event(sensed: Option<crate::CreatureLocation>) -> GameEvent {
        GameEvent::HuntedCreatureTrackingStarted {
            tracking: Box::new(crate::HuntedTracking {
                creature: id("test.creature.mooncalf"),
                scene: id("test.scene.c"),
                sensed,
            }),
        }
    }

    #[test]
    fn recall_keeps_the_latest_studied_facts_and_sensed_location() {
        let (mut state, catalog) = fixture();
        let creature = id("test.creature.mooncalf");
        let scene = id("test.scene.c");
        let tracks = mooncalf_tracks(20);
        state.world.as_mut().unwrap().clock.total_minutes = 25;
        state.hunted_creature = Some(tracks.clone());
        state.hunted_tracking = Some(crate::HuntedTracking {
            creature: creature.clone(),
            scene: scene.clone(),
            sensed: None,
        });
        state.event_log = vec![
            GameEvent::SceneChoiceResolved {
                choice_id: "study-mooncalf-tracks".to_owned(),
            },
            track_study_event(mooncalf_tracks(15), None),
            GameEvent::ClockAdvanced { minutes: 10 },
            GameEvent::SceneChoiceResolved {
                choice_id: "repeat-mooncalf-track-study".to_owned(),
            },
            track_study_event(tracks.clone(), Some(creature.clone())),
            GameEvent::ClockAdvanced { minutes: 10 },
            tracking_event(Some(crate::CreatureLocation {
                direction: crate::CreatureDirection::East,
                distance_feet: 15,
            })),
            GameEvent::ClockAdvanced { minutes: 5 },
            tracking_event(Some(crate::CreatureLocation {
                direction: crate::CreatureDirection::North,
                distance_feet: 20,
            })),
            tracking_event(None),
        ];

        let memories = recent_memories(&state, &catalog);
        assert_eq!(
            memories.track_studies,
            vec![TrackStudyMemory {
                tracks,
                learned_at: WorldClock { total_minutes: 20 },
            }]
        );
        assert_eq!(
            memories.hunted_tracking,
            vec![HuntedTrackingMemory {
                tracking: crate::HuntedTracking {
                    creature,
                    scene,
                    sensed: Some(crate::CreatureLocation {
                        direction: crate::CreatureDirection::North,
                        distance_feet: 20,
                    }),
                },
                observed_at: WorldClock { total_minutes: 25 },
            }]
        );
        let restored: GameState = ron::from_str(&ron::to_string(&state).unwrap()).unwrap();
        assert_eq!(recent_memories(&restored, &catalog), memories);

        let mut without_recall = state.clone();
        without_recall.character.as_mut().unwrap().features.clear();
        assert!(
            recent_memories(&without_recall, &catalog)
                .track_studies
                .is_empty()
        );
        assert!(
            recent_memories(&without_recall, &catalog)
                .hunted_tracking
                .is_empty()
        );

        state.world.as_mut().unwrap().clock.total_minutes += 43_201;
        state
            .event_log
            .push(GameEvent::ClockAdvanced { minutes: 43_201 });
        let expired = recent_memories(&state, &catalog);
        assert!(expired.track_studies.is_empty());
        assert!(expired.hunted_tracking.is_empty());
    }

    #[test]
    fn recall_keeps_the_latest_accepted_residence_invitation() {
        let (mut state, catalog) = fixture();
        let residence_id = id("test.residence.iren");
        let first_occupant = id("test.actor.iren");
        let latest_occupant = id("test.actor.rowan");
        let residence = crate::ResidenceDefinition {
            id: residence_id.clone(),
            occupants: BTreeSet::from([first_occupant.clone(), latest_occupant.clone()]),
            invitation_feature: id("test.feature.invitation"),
        };
        state.world.as_mut().unwrap().clock.total_minutes = 45;
        state
            .residence_invitations
            .insert(residence_id.clone(), latest_occupant.clone());
        state.event_log = vec![
            GameEvent::SceneChoiceResolved {
                choice_id: "invite-from-iren".to_owned(),
            },
            GameEvent::ResidenceInvitationGranted {
                residence: Box::new(residence.clone()),
                occupant: first_occupant,
            },
            GameEvent::SceneChoiceResolved {
                choice_id: "invite-from-rowan".to_owned(),
            },
            GameEvent::ResidenceInvitationGranted {
                residence: Box::new(residence.clone()),
                occupant: latest_occupant.clone(),
            },
            GameEvent::SceneChoiceResolved {
                choice_id: "invalid-inviter".to_owned(),
            },
            GameEvent::ResidenceInvitationGranted {
                residence: Box::new(residence),
                occupant: id("test.actor.stranger"),
            },
        ];

        let memories = recent_memories(&state, &catalog);
        assert_eq!(
            memories.residence_invitations,
            vec![ResidenceInvitationMemory {
                residence: residence_id,
                occupant: latest_occupant,
                received_at: WorldClock { total_minutes: 45 },
            }]
        );
        let restored: GameState = ron::from_str(&ron::to_string(&state).unwrap()).unwrap();
        assert_eq!(
            recent_memories(&restored, &catalog).residence_invitations,
            memories.residence_invitations
        );

        let mut without_recall = state.clone();
        without_recall.character.as_mut().unwrap().features.clear();
        assert!(
            recent_memories(&without_recall, &catalog)
                .residence_invitations
                .is_empty()
        );

        state.world.as_mut().unwrap().clock.total_minutes += 43_201;
        state
            .event_log
            .push(GameEvent::ClockAdvanced { minutes: 43_201 });
        assert!(
            recent_memories(&state, &catalog)
                .residence_invitations
                .is_empty()
        );
    }

    #[test]
    fn recall_keeps_the_latest_disguise_inspection_per_condition_and_observer() {
        let (mut state, catalog) = fixture();
        let roll = |total: u8| crate::DiceRoll {
            request: crate::DiceRollRequest {
                label: "Investigation".to_owned(),
                dice: vec![crate::DiceGroup {
                    count: 1,
                    sides: 20,
                }],
                modifier: 0,
                mode: crate::RollMode::Normal,
                drop_lowest: 0,
                drop_highest: 0,
                d20_floor: None,
            },
            dice: vec![crate::RolledDie {
                sides: 20,
                value: total,
                kept: true,
            }],
            total: i16::from(total),
        };
        let inspection =
            |condition: &str, observer: &str, total, recognized| GameEvent::DisguiseInspected {
                condition: id(condition),
                observer: id(observer),
                name: match observer {
                    "test.actor.iren" => "Iren".to_owned(),
                    _ => "Rowan".to_owned(),
                },
                dc: 15,
                roll: Box::new(roll(total)),
                recognized,
            };
        state.world.as_mut().unwrap().clock.total_minutes = 36;
        state.event_log = vec![
            inspection("test.condition.crinus", "test.actor.iren", 8, false),
            GameEvent::ClockAdvanced { minutes: 30 },
            inspection("test.condition.crinus", "test.actor.iren", 18, true),
            GameEvent::ClockAdvanced { minutes: 5 },
            inspection("test.condition.crinus", "test.actor.rowan", 11, false),
            GameEvent::ClockAdvanced { minutes: 1 },
            inspection("test.condition.polyjuice", "test.actor.iren", 15, false),
        ];

        let memories = recent_memories(&state, &catalog);
        assert_eq!(
            memories.disguise_inspections,
            vec![
                DisguiseInspectionMemory {
                    condition: id("test.condition.polyjuice"),
                    observer: id("test.actor.iren"),
                    name: "Iren".to_owned(),
                    dc: 15,
                    roll: roll(15),
                    recognized: false,
                    inspected_at: WorldClock { total_minutes: 36 },
                },
                DisguiseInspectionMemory {
                    condition: id("test.condition.crinus"),
                    observer: id("test.actor.rowan"),
                    name: "Rowan".to_owned(),
                    dc: 15,
                    roll: roll(11),
                    recognized: false,
                    inspected_at: WorldClock { total_minutes: 35 },
                },
                DisguiseInspectionMemory {
                    condition: id("test.condition.crinus"),
                    observer: id("test.actor.iren"),
                    name: "Iren".to_owned(),
                    dc: 15,
                    roll: roll(18),
                    recognized: true,
                    inspected_at: WorldClock { total_minutes: 30 },
                },
            ]
        );
        let restored: GameState = ron::from_str(&ron::to_string(&state).unwrap()).unwrap();
        assert_eq!(
            recent_memories(&restored, &catalog).disguise_inspections,
            memories.disguise_inspections
        );

        let mut without_recall = state.clone();
        without_recall.character.as_mut().unwrap().features.clear();
        assert!(
            recent_memories(&without_recall, &catalog)
                .disguise_inspections
                .is_empty()
        );

        state.world.as_mut().unwrap().clock.total_minutes += 43_201;
        state
            .event_log
            .push(GameEvent::ClockAdvanced { minutes: 43_201 });
        assert!(
            recent_memories(&state, &catalog)
                .disguise_inspections
                .is_empty()
        );
    }

    fn scene_check_events(
        choice_id: &str,
        ability: crate::Ability,
        roll_value: u8,
        modifier: i8,
        dc: u8,
        success: bool,
    ) -> Vec<GameEvent> {
        let total = i16::from(roll_value) + i16::from(modifier);
        let roll = crate::DiceRoll {
            request: crate::DiceRollRequest {
                label: "Scene check".to_owned(),
                dice: vec![crate::DiceGroup {
                    count: 1,
                    sides: 20,
                }],
                modifier: i16::from(modifier),
                mode: crate::RollMode::Normal,
                drop_lowest: 0,
                drop_highest: 0,
                d20_floor: None,
            },
            dice: vec![crate::RolledDie {
                sides: 20,
                value: roll_value,
                kept: true,
            }],
            total,
        };
        vec![
            GameEvent::SceneChoiceResolved {
                choice_id: choice_id.to_owned(),
            },
            GameEvent::DiceRolled {
                roll: Box::new(roll.clone()),
            },
            GameEvent::AbilityCheckRolled {
                ability,
                dc,
                roll: roll_value,
                modifier,
                total,
                success,
                dice: Some(Box::new(roll)),
            },
        ]
    }

    fn active_scene_check_history(state: &mut GameState) {
        state.world.as_mut().unwrap().clock.total_minutes = 15;
        state.event_log = vec![GameEvent::AbilityCheckRolled {
            ability: crate::Ability::Strength,
            dc: 10,
            roll: 15,
            modifier: 0,
            total: 15,
            success: true,
            dice: None,
        }];
        state.event_log.extend([
            GameEvent::SceneChoiceResolved {
                choice_id: "legacy_check".to_owned(),
            },
            GameEvent::AbilityCheckRolled {
                ability: crate::Ability::Charisma,
                dc: 10,
                roll: 9,
                modifier: 2,
                total: 11,
                success: true,
                dice: None,
            },
        ]);
        state.event_log.extend(scene_check_events(
            "search_route",
            crate::Ability::Intelligence,
            7,
            1,
            12,
            false,
        ));
        state
            .event_log
            .push(GameEvent::ClockAdvanced { minutes: 10 });
        state.event_log.extend(scene_check_events(
            "search_route",
            crate::Ability::Intelligence,
            16,
            1,
            12,
            true,
        ));
        state
            .event_log
            .push(GameEvent::ClockAdvanced { minutes: 5 });
        state.event_log.extend(scene_check_events(
            "follow_bell",
            crate::Ability::Wisdom,
            8,
            -1,
            12,
            false,
        ));
        state
            .event_log
            .push(GameEvent::PassiveAbilityCheckResolved(crate::CheckResult {
                ability: crate::Ability::Wisdom,
                dc: 12,
                roll: 10,
                modifier: 2,
                total: 12,
                success: true,
                dice: None,
            }));
        state.event_log.extend([
            GameEvent::SceneChoiceResolved {
                choice_id: "stealth_opening".to_owned(),
            },
            GameEvent::AbilityCheckRolled {
                ability: crate::Ability::Dexterity,
                dc: 12,
                roll: 15,
                modifier: -2,
                total: 13,
                success: true,
                dice: None,
            },
            GameEvent::StealthOpeningResolved {
                approach_total: 13,
                detection_total: 12,
                outcome: crate::StealthOpeningOutcome::Partial,
            },
        ]);
    }

    #[test]
    fn recall_keeps_the_latest_active_check_per_scene_choice() {
        let (mut state, catalog) = fixture();
        active_scene_check_history(&mut state);

        let memories = recent_memories(&state, &catalog).scene_checks;
        assert_eq!(memories.len(), 3);
        assert_eq!(memories[0].choice_id, "follow_bell");
        assert_eq!(memories[0].ability, crate::Ability::Wisdom);
        assert_eq!(memories[0].roll, 8);
        assert_eq!(memories[0].modifier, -1);
        assert_eq!(memories[0].total, 7);
        assert!(!memories[0].success);
        assert_eq!(memories[0].completed_at.total_minutes, 15);
        assert_eq!(memories[1].choice_id, "search_route");
        assert_eq!(memories[1].roll, 16);
        assert_eq!(memories[1].total, 17);
        assert!(memories[1].success);
        assert_eq!(memories[1].completed_at.total_minutes, 10);
        assert!(memories[1].dice.is_some());
        assert_eq!(memories[2].choice_id, "legacy_check");
        assert_eq!(memories[2].dice, None);

        let restored: GameState = ron::from_str(&ron::to_string(&state).unwrap()).unwrap();
        assert_eq!(recent_memories(&restored, &catalog).scene_checks, memories);

        let mut without_recall = state.clone();
        without_recall.character.as_mut().unwrap().features.clear();
        assert!(
            recent_memories(&without_recall, &catalog)
                .scene_checks
                .is_empty()
        );

        state.world.as_mut().unwrap().clock.total_minutes += 43_201;
        state
            .event_log
            .push(GameEvent::ClockAdvanced { minutes: 43_201 });
        assert!(recent_memories(&state, &catalog).scene_checks.is_empty());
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
