//! Schedule rules and deterministic actor-location resolution.

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

use crate::{ContentId, GameState, WorldClock};
/// Weekdays in a seven-day cycle beginning on the first campaign day.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Weekday {
    /// First day.
    Monday,
    /// Second day.
    Tuesday,
    /// Third day.
    Wednesday,
    /// Fourth day.
    Thursday,
    /// Fifth day.
    Friday,
    /// Sixth day.
    Saturday,
    /// Seventh day.
    Sunday,
}

impl Weekday {
    /// Resolves a weekday from the zero-based elapsed day.
    #[must_use]
    pub const fn from_day(day: u64) -> Self {
        match day % 7 {
            0 => Self::Monday,
            1 => Self::Tuesday,
            2 => Self::Wednesday,
            3 => Self::Thursday,
            4 => Self::Friday,
            5 => Self::Saturday,
            _ => Self::Sunday,
        }
    }

    /// Returns the zero-based position in the week.
    #[must_use]
    pub const fn offset(self) -> u64 {
        match self {
            Self::Monday => 0,
            Self::Tuesday => 1,
            Self::Wednesday => 2,
            Self::Thursday => 3,
            Self::Friday => 4,
            Self::Saturday => 5,
            Self::Sunday => 6,
        }
    }
}

/// Broad time bands used by authored dialogue.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum TimeOfDay {
    /// 05:00 through 06:59.
    Dawn,
    /// 07:00 through 11:59.
    Morning,
    /// 12:00 through 16:59.
    Afternoon,
    /// 17:00 through 20:59.
    Evening,
    /// All remaining hours.
    Night,
}

impl TimeOfDay {
    /// Resolves the time band from a minute within a day.
    #[must_use]
    pub const fn from_minute(minute: u16) -> Self {
        match minute {
            300..=419 => Self::Dawn,
            420..=719 => Self::Morning,
            720..=1019 => Self::Afternoon,
            1020..=1259 => Self::Evening,
            _ => Self::Night,
        }
    }
}

/// A typed time condition for dialogue and schedule selection.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum DialogueTimeCondition {
    /// Match the current time band.
    TimeOfDay(TimeOfDay),
    /// Match the current weekday.
    Weekday(Weekday),
    /// Match an inclusive range of zero-based elapsed days.
    DayRange {
        /// First zero-based day.
        first: u64,
        /// Last zero-based day.
        last: u64,
    },
    /// Match before this minute of day.
    BeforeMinute(u16),
    /// Match at or after this minute of day.
    AfterMinute(u16),
    /// Match an active calendar activity.
    DuringActivity(ContentId),
    /// Match a previously completed calendar activity.
    ActivityCompleted(ContentId),
}

impl DialogueTimeCondition {
    /// Evaluates the condition against the shared clock and activity history.
    #[must_use]
    pub fn matches(
        &self,
        clock: WorldClock,
        active: Option<&ContentId>,
        completed: &[ContentId],
    ) -> bool {
        let minute = clock.minute_of_day();
        let day = clock.total_minutes / 1440;
        match self {
            Self::TimeOfDay(band) => TimeOfDay::from_minute(minute) == *band,
            Self::Weekday(day_of_week) => Weekday::from_day(day) == *day_of_week,
            Self::DayRange { first, last } => (*first..=*last).contains(&day),
            Self::BeforeMinute(limit) => minute < *limit,
            Self::AfterMinute(limit) => minute >= *limit,
            Self::DuringActivity(id) => active == Some(id),
            Self::ActivityCompleted(id) => completed.contains(id),
        }
    }
}

/// A flag condition for an NPC's schedule slot.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ScheduleCondition {
    /// Story flag to inspect.
    pub flag: String,
    /// Required flag value.
    pub value: i32,
}

impl ScheduleCondition {
    /// Tests the condition against the current story flags.
    #[must_use]
    pub fn matches(&self, state: &GameState) -> bool {
        state.flags.get(&self.flag).copied().unwrap_or_default() == self.value
    }
}

/// A weekly location window for one NPC.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NpcScheduleSlot {
    /// Stable tie-breaking identifier.
    pub id: String,
    /// Days on which this slot is active.
    pub weekdays: Vec<Weekday>,
    /// Inclusive minute of day.
    pub start_minute: u16,
    /// Exclusive minute of day.
    pub end_minute: u16,
    /// Location occupied during the slot.
    pub location: ContentId,
    /// Higher values take precedence.
    pub priority: i16,
    /// Required story flags.
    #[serde(default)]
    pub conditions: Vec<ScheduleCondition>,
}

/// An NPC's default location and weekly schedule.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NpcScheduleDefinition {
    /// Actor whose location is resolved.
    pub actor: ContentId,
    /// Location used outside scheduled slots.
    pub default_location: ContentId,
    /// Authored windows.
    pub slots: Vec<NpcScheduleSlot>,
    /// Optional discovery flag for displaying the schedule in the planner.
    #[serde(default)]
    pub known_when: Option<ScheduleCondition>,
}

impl NpcScheduleDefinition {
    /// Returns whether the player has discovered this schedule.
    #[must_use]
    pub fn is_known(&self, state: &GameState) -> bool {
        self.known_when
            .as_ref()
            .is_none_or(|flag| flag.matches(state))
    }
}

/// A temporary location override with an exclusive end.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ScheduleOverride {
    /// Location during the override.
    pub location: ContentId,
    /// Inclusive absolute world minute.
    pub begins: u64,
    /// Exclusive absolute world minute.
    pub ends: u64,
    /// Stable reason for the override.
    pub reason: ContentId,
}

/// Resolves an actor's location using priority and stable ID ordering.
#[must_use]
pub fn resolve_npc_location(
    definition: &NpcScheduleDefinition,
    override_: Option<&ScheduleOverride>,
    state: &GameState,
) -> ContentId {
    let clock = state
        .world
        .as_ref()
        .map_or(WorldClock { total_minutes: 0 }, |world| world.clock);
    resolve_npc_location_at(definition, override_, state, clock)
}

pub(crate) fn resolve_npc_location_at(
    definition: &NpcScheduleDefinition,
    override_: Option<&ScheduleOverride>,
    state: &GameState,
    clock: WorldClock,
) -> ContentId {
    if let Some(override_) = override_
        && (override_.begins..override_.ends).contains(&clock.total_minutes)
    {
        return override_.location.clone();
    }
    let day = Weekday::from_day(clock.total_minutes / 1440);
    let minute = clock.minute_of_day();
    definition
        .slots
        .iter()
        .filter(|slot| {
            slot.weekdays.contains(&day)
                && (slot.start_minute..slot.end_minute).contains(&minute)
                && slot
                    .conditions
                    .iter()
                    .all(|condition| condition.matches(state))
        })
        .max_by(|left, right| {
            left.priority
                .cmp(&right.priority)
                .then_with(|| right.id.cmp(&left.id))
        })
        .map_or_else(
            || definition.default_location.clone(),
            |slot| slot.location.clone(),
        )
}

/// Finds the next location change within one week using the current story flags.
#[must_use]
pub fn next_npc_location_change(
    definition: &NpcScheduleDefinition,
    override_: Option<&ScheduleOverride>,
    state: &GameState,
    clock: WorldClock,
) -> Option<(WorldClock, ContentId)> {
    let end = clock.total_minutes.saturating_add(7 * 1440);
    let current = resolve_npc_location_at(definition, override_, state, clock);
    let mut boundaries = BTreeSet::new();
    for day in clock.total_minutes / 1440..=end / 1440 {
        let Some(base) = day.checked_mul(1440) else {
            continue;
        };
        for slot in &definition.slots {
            if slot.weekdays.contains(&Weekday::from_day(day)) {
                for minute in [slot.start_minute, slot.end_minute] {
                    if let Some(boundary) = base.checked_add(u64::from(minute))
                        && (clock.total_minutes..=end).contains(&boundary)
                    {
                        boundaries.insert(boundary);
                    }
                }
            }
        }
    }
    if let Some(override_) = override_ {
        for boundary in [override_.begins, override_.ends] {
            if (clock.total_minutes..=end).contains(&boundary) {
                boundaries.insert(boundary);
            }
        }
    }
    boundaries.into_iter().find_map(|minute| {
        if minute <= clock.total_minutes {
            return None;
        }
        let at = WorldClock {
            total_minutes: minute,
        };
        let location = resolve_npc_location_at(definition, override_, state, at);
        (location != current).then_some((at, location))
    })
}
