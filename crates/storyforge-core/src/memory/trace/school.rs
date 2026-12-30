//! Reconstructs quest and class knowledge from recorded school events.

use super::{ClassMemory, ContentId, MemoryTrace, QuestMemory};
use crate::{GameEvent, GameState, QuestMemoryChange, WorldClock};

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
    pub(super) fn record_quest(&mut self, event: &crate::QuestSchoolEvent, state: &GameState) {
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

    pub(super) fn record_class(
        &mut self,
        event: &crate::QuestSchoolEvent,
        state: &GameState,
    ) -> bool {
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
}
