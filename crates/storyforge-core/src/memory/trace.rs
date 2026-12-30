//! Reconstructs recent player knowledge from the saved event timeline.

mod checks;
mod companions;
mod hunting;
mod inspections;
mod invitations;
mod knowledge;
mod school;

use std::collections::BTreeSet;

use super::{
    AuraMemory, CipherMemory, ClassMemory, CompanionReturnMemory, ContentId,
    DisguiseInspectionMemory, ExamMemory, HeardRumorMemory, HuntedTrackingMemory, MagicItemMemory,
    ObservationMemory, PuzzleHintMemory, QuestMemory, RecentMemories, RecipeMemory,
    ResidenceInvitationMemory, RulesetCatalog, SceneCheckMemory, SceneMemory, TestimonyMemory,
    TrackStudyMemory, TravelEventMemory, scene_recall_days,
};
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
        track_studies: trace.track_studies,
        hunted_tracking: trace.hunted_tracking,
        residence_invitations: trace.residence_invitations,
        disguise_inspections: trace.disguise_inspections,
        scene_checks: trace.scene_checks,
        companion_returns: trace.companion_returns,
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
        track_studies: Vec::new(),
        track_study_ids: BTreeSet::new(),
        hunted_tracking: Vec::new(),
        hunted_tracking_ids: BTreeSet::new(),
        residence_invitations: Vec::new(),
        residence_invitation_ids: BTreeSet::new(),
        disguise_inspections: Vec::new(),
        disguise_inspection_ids: BTreeSet::new(),
        scene_checks: Vec::new(),
        scene_check_ids: BTreeSet::new(),
        companion_returns: Vec::new(),
        companion_return_ids: BTreeSet::new(),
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
    track_studies: Vec<TrackStudyMemory>,
    track_study_ids: BTreeSet<ContentId>,
    hunted_tracking: Vec<HuntedTrackingMemory>,
    hunted_tracking_ids: BTreeSet<ContentId>,
    residence_invitations: Vec<ResidenceInvitationMemory>,
    residence_invitation_ids: BTreeSet<ContentId>,
    disguise_inspections: Vec<DisguiseInspectionMemory>,
    disguise_inspection_ids: BTreeSet<(ContentId, ContentId)>,
    scene_checks: Vec<SceneCheckMemory>,
    scene_check_ids: BTreeSet<(ContentId, String)>,
    companion_returns: Vec<CompanionReturnMemory>,
    companion_return_ids: BTreeSet<u64>,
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
                GameEvent::CreatureTracksStudied { tracks, .. } => {
                    self.record_track_study(tracks, events.get(index + 1));
                }
                GameEvent::HuntedCreatureTrackingStarted { tracking } => {
                    self.record_hunted_tracking(tracking);
                }
                GameEvent::ResidenceInvitationGranted {
                    residence,
                    occupant,
                } => self.record_residence_invitation(residence, occupant, state),
                GameEvent::DisguiseInspected {
                    condition,
                    observer,
                    name,
                    dc,
                    roll,
                    recognized,
                } => self.record_disguise_inspection(
                    condition,
                    observer,
                    name,
                    *dc,
                    roll,
                    *recognized,
                ),
                GameEvent::AbilityCheckRolled { .. } => self.record_scene_check(events, index),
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
