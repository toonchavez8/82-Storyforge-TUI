use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

use crate::ContentId;

/// A content-authored hook that becomes eligible after a clock threshold.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ScheduleHookSetup {
    /// Stable hook identifier.
    pub id: ContentId,
    /// Absolute minute threshold.
    pub at_minute: u64,
    /// Optional flag key.
    pub flag_key: Option<String>,
    /// Optional flag value.
    pub flag_value: Option<i32>,
    /// Optional scene target.
    pub target_scene: Option<ContentId>,
}

/// One deterministic event that may occur on a journey segment.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TravelEventSetup {
    /// Stable event identifier.
    pub id: ContentId,
    /// Event title.
    pub title: String,
    /// Event description.
    pub description: String,
    /// Optional flag key.
    pub flag_key: Option<String>,
    /// Optional flag value.
    pub flag_value: Option<i32>,
    /// Optional scene target.
    pub target_scene: Option<ContentId>,
}

/// Content-independent travel setup passed from a validated campaign.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct JourneySetup {
    /// Stable route identifier.
    pub route_id: ContentId,
    /// Route origin.
    pub from: ContentId,
    /// Route destination.
    pub to: ContentId,
    /// Route length in one-hour segments.
    pub distance: u32,
    /// Candidate events grouped by segment.
    pub event_slots: Vec<Vec<TravelEventSetup>>,
    /// Destination rest permission.
    pub destination_can_rest: bool,
}

/// Runtime journey state persisted while travel is in progress.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct JourneyState {
    /// Authored route setup.
    pub setup: JourneySetup,
    /// Completed segment count.
    pub progress: u32,
    /// Persisted event selections.
    pub planned_events: Vec<Option<TravelEventSetup>>,
    /// Events that have fired.
    pub triggered_events: BTreeSet<u32>,
}

/// The world clock expressed as absolute minutes from campaign start.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct WorldClock {
    /// Elapsed minutes.
    pub total_minutes: u64,
}

impl WorldClock {
    #[must_use]
    /// Returns the one-based in-game day.
    pub const fn day(self) -> u64 {
        self.total_minutes / 1_440 + 1
    }

    #[must_use]
    /// Returns the minute within the current day.
    pub const fn minute_of_day(self) -> u16 {
        (self.total_minutes % 1_440) as u16
    }

    #[must_use]
    /// Returns the compact status-bar representation.
    pub fn display(self) -> String {
        let minute = self.minute_of_day();
        format!("Day {} {:02}:{:02}", self.day(), minute / 60, minute % 60)
    }
}

/// Authoritative world state saved with the game aggregate.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WorldState {
    /// Current location outside travel.
    pub current_location: ContentId,
    /// Authoritative in-game clock.
    pub clock: WorldClock,
    /// Active journey, if any.
    pub journey: Option<JourneyState>,
    /// Whether the current location permits rest.
    pub can_rest: bool,
    /// Authored clock hooks.
    pub schedules: Vec<ScheduleHookSetup>,
    /// Hooks that already fired.
    pub triggered_schedules: BTreeSet<ContentId>,
    /// Most recent travel event and its display text.
    pub last_travel_event: Option<TravelEventSetup>,
}

impl WorldState {
    /// Creates a new world at the campaign starting location.
    #[must_use]
    pub fn new(
        current_location: ContentId,
        can_rest: bool,
        schedules: Vec<ScheduleHookSetup>,
    ) -> Self {
        Self {
            current_location,
            clock: WorldClock { total_minutes: 0 },
            journey: None,
            can_rest,
            schedules,
            triggered_schedules: BTreeSet::new(),
            last_travel_event: None,
        }
    }
}
