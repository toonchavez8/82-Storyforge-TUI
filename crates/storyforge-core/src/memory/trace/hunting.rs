//! Captures creature facts the player learned by studying tracks or tracking.

use super::{HuntedTrackingMemory, MemoryTrace, TrackStudyMemory};
use crate::{GameEvent, WorldClock};

impl MemoryTrace {
    /// Records the latest validated track study for one creature.
    pub(super) fn record_track_study(
        &mut self,
        tracks: &crate::CreatureTracks,
        following_event: Option<&GameEvent>,
    ) {
        // The study event precedes its ten-minute clock event. While walking
        // backward, the cursor is at the study's start; remember the completion.
        let Some(GameEvent::ClockAdvanced { minutes: 10 }) = following_event else {
            return;
        };
        let Some(completed_at) = self.cursor.checked_add(10) else {
            return;
        };
        if !tracks.is_valid() || !self.track_study_ids.insert(tracks.creature.clone()) {
            return;
        }
        self.track_studies.push(TrackStudyMemory {
            tracks: tracks.clone(),
            learned_at: WorldClock {
                total_minutes: completed_at,
            },
        });
    }

    /// Keeps only the latest valid in-range location sensed for a creature.
    pub(super) fn record_hunted_tracking(&mut self, tracking: &crate::HuntedTracking) {
        let Some(location) = tracking.sensed else {
            // An out-of-range result did not reveal the creature's location.
            return;
        };
        if tracking.scene != self.scene
            || !location.is_valid()
            || !self.hunted_tracking_ids.insert(tracking.creature.clone())
        {
            return;
        }
        self.hunted_tracking.push(HuntedTrackingMemory {
            tracking: tracking.clone(),
            observed_at: WorldClock {
                total_minutes: self.cursor,
            },
        });
    }
}
