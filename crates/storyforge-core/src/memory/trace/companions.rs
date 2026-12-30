//! Reconstructs companion reports the player explicitly read.

use super::MemoryTrace;
use crate::{
    AssignmentStatus, CompanionReturnMemory, CompanionWorldCommand, CompanionWorldEvent, GameState,
    WorldClock,
};

impl MemoryTrace {
    /// Records only an acknowledged, unchanged return report from the saved event log.
    pub(super) fn record_companion_return(
        &mut self,
        event: &CompanionWorldEvent,
        state: &GameState,
    ) {
        let CompanionWorldCommand::Acknowledge { assignment } = &event.command else {
            return;
        };
        let Some(update) = &event.changes.summary else {
            return;
        };
        let Some(previous) = &update.previous else {
            return;
        };
        let current = &update.current;

        let Some(assignment_state) = state.companion_world.assignments.get(assignment) else {
            return;
        };
        let Some(saved_summary) = state.companion_world.summaries.get(assignment) else {
            return;
        };
        let mut expected = previous.clone();
        expected.acknowledged = true;
        if event.at != self.cursor
            || self.cursor < self.oldest
            || previous.acknowledged
            || current != &expected
            || current.assignment != *assignment
            || saved_summary != current
            || assignment_state.actor != current.actor
            || assignment_state.activity != current.activity
            || !matches!(
                assignment_state.status,
                AssignmentStatus::Completed | AssignmentStatus::Interrupted
            )
            || !self.companion_return_ids.insert(*assignment)
        {
            return;
        }

        self.companion_returns.push(CompanionReturnMemory {
            assignment: *assignment,
            actor: current.actor.clone(),
            activity: current.activity.clone(),
            success: current.success,
            roll: current.roll,
            read_at: WorldClock {
                total_minutes: event.at,
            },
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        AtomicEffect, CharacterAggregate, CompanionWorldChanges, ContentId, DowntimeAssignment,
        DowntimeSummary, FeatureDefinition, GameEvent, RulesetCatalog, SummaryUpdate, WorldState,
        recent_memories,
    };

    fn id(value: &str) -> ContentId {
        ContentId::new(value).expect("valid test identifier")
    }

    fn fixture() -> (GameState, RulesetCatalog, GameEvent) {
        let actor = id("test.actor.iona");
        let activity = id("test.activity.research");
        let summary = DowntimeSummary {
            assignment: 4,
            actor: actor.clone(),
            activity: activity.clone(),
            success: true,
            roll: Some(15),
            acknowledged: true,
        };
        let mut state = GameState::new(id("test.scene.hall"));
        let mut world = WorldState::new(id("test.location.hall"), true, vec![]);
        world.clock.total_minutes = 25;
        state.world = Some(world);
        state.companion_world.assignments.insert(
            4,
            DowntimeAssignment {
                id: 4,
                actor,
                activity,
                location: id("test.location.archive"),
                goal: None,
                starts: 0,
                ends: 5,
                return_location: id("test.location.hall"),
                arc: None,
                return_at: Some(10),
                interrupted: false,
                status: AssignmentStatus::Completed,
                pending_effects: Vec::new(),
            },
        );
        state.companion_world.summaries.insert(4, summary.clone());
        let previous = DowntimeSummary {
            acknowledged: false,
            ..summary.clone()
        };
        let event = GameEvent::CompanionWorld(Box::new(CompanionWorldEvent {
            command: CompanionWorldCommand::Acknowledge { assignment: 4 },
            at: 10,
            changes: CompanionWorldChanges {
                summary: Some(SummaryUpdate {
                    previous: Some(previous),
                    current: summary,
                }),
                ..Default::default()
            },
        }));
        state.event_log = vec![event.clone(), GameEvent::ClockAdvanced { minutes: 15 }];

        let feature = id("test.feature.recall");
        let catalog = RulesetCatalog {
            features: vec![FeatureDefinition {
                id: feature.clone(),
                title: "Recall".into(),
                description: String::new(),
                prerequisites: vec![],
                effects: vec![AtomicEffect::RecallSeenScenes { days: 30 }],
            }],
            ..Default::default()
        };
        let mut character = CharacterAggregate::new(id("test.ruleset"), "test".into());
        character.features.insert(feature);
        state.character = Some(character);
        (state, catalog, event)
    }

    #[test]
    fn recall_records_only_a_current_acknowledged_return_summary() {
        let (state, catalog, _) = fixture();
        let memories = recent_memories(&state, &catalog).companion_returns;
        assert_eq!(memories.len(), 1);
        assert_eq!(memories[0].assignment, 4);
        assert_eq!(memories[0].actor, id("test.actor.iona"));
        assert_eq!(memories[0].activity, id("test.activity.research"));
        assert!(memories[0].success);
        assert_eq!(memories[0].roll, Some(15));
        assert_eq!(memories[0].read_at, WorldClock { total_minutes: 10 });

        let restored: GameState = ron::from_str(&ron::to_string(&state).unwrap()).unwrap();
        assert_eq!(
            recent_memories(&restored, &catalog).companion_returns,
            memories
        );
    }

    #[test]
    fn recall_rejects_mismatched_or_unread_companion_summaries() {
        let (mut state, catalog, GameEvent::CompanionWorld(event)) = fixture() else {
            unreachable!("fixture creates a companion event")
        };

        let mut mismatched_time = (*event).clone();
        mismatched_time.at = 9;
        state.event_log = vec![GameEvent::CompanionWorld(Box::new(mismatched_time))];
        assert!(
            recent_memories(&state, &catalog)
                .companion_returns
                .is_empty()
        );

        let mut forged_update = (*event).clone();
        let update = forged_update.changes.summary.as_mut().unwrap();
        update.current.success = false;
        state.event_log = vec![GameEvent::CompanionWorld(Box::new(forged_update))];
        assert!(
            recent_memories(&state, &catalog)
                .companion_returns
                .is_empty()
        );

        let mut unread_update = (*event).clone();
        unread_update
            .changes
            .summary
            .as_mut()
            .unwrap()
            .current
            .acknowledged = false;
        state.event_log = vec![GameEvent::CompanionWorld(Box::new(unread_update))];
        assert!(
            recent_memories(&state, &catalog)
                .companion_returns
                .is_empty()
        );

        let (mut wrong_assignment, catalog, event) = fixture();
        wrong_assignment
            .companion_world
            .assignments
            .get_mut(&4)
            .unwrap()
            .activity = id("test.activity.other");
        wrong_assignment.event_log = vec![event];
        assert!(
            recent_memories(&wrong_assignment, &catalog)
                .companion_returns
                .is_empty()
        );

        let (mut no_feature, catalog, event) = fixture();
        no_feature.character.as_mut().unwrap().features.clear();
        no_feature.event_log = vec![event];
        assert!(
            recent_memories(&no_feature, &catalog)
                .companion_returns
                .is_empty()
        );
    }

    #[test]
    fn recall_expires_return_summaries_at_the_feature_window_boundary() {
        let (mut state, catalog, event) = fixture();
        state.world.as_mut().unwrap().clock.total_minutes = 10 + 30 * 1_440;
        state.event_log = vec![
            event,
            GameEvent::ClockAdvanced {
                minutes: 30 * 1_440,
            },
        ];
        assert_eq!(recent_memories(&state, &catalog).companion_returns.len(), 1);

        state.world.as_mut().unwrap().clock.total_minutes += 1;
        state
            .event_log
            .push(GameEvent::ClockAdvanced { minutes: 1 });
        assert!(
            recent_memories(&state, &catalog)
                .companion_returns
                .is_empty()
        );
    }
}
