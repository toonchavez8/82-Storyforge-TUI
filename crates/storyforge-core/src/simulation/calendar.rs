//! Recurring school activities and their concrete clock occurrences.

use serde::{Deserialize, Serialize};

use super::{ScheduleCondition, SimulationError, Weekday};
use crate::{ContentId, GameState};
/// Kind of an authored school activity.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum SchoolActivityKind {
    /// A lesson.
    Class,
    /// A club meeting.
    Club,
    /// An examination.
    Exam,
    /// A meal.
    Meal,
    /// A curfew.
    Curfew,
    /// A holiday.
    Holiday,
    /// A match.
    Match,
    /// A ceremony.
    Ceremony,
}

/// A recurring activity on the shared clock.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CalendarEventDefinition {
    /// Stable activity identifier.
    pub id: ContentId,
    /// Player-facing title.
    pub title: String,
    /// Activity category.
    pub kind: SchoolActivityKind,
    /// Recurring weekdays.
    #[serde(default)]
    pub weekdays: Vec<Weekday>,
    /// Additional zero-based elapsed days.
    #[serde(default)]
    pub specific_days: Vec<u64>,
    /// Minute within the day when the activity starts.
    pub start_minute: u16,
    /// Duration in world minutes.
    pub duration_minutes: u16,
    /// Location where the activity occurs.
    pub location: ContentId,
    /// Optional scene associated with the activity.
    #[serde(default)]
    pub scene: Option<ContentId>,
    /// Optional discovery flag for showing the activity in the planner.
    #[serde(default)]
    pub known_when: Option<ScheduleCondition>,
}

/// A concrete occurrence with absolute world times.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ActivityOccurrence {
    /// Definition that produced this occurrence.
    pub definition: ContentId,
    /// Inclusive start minute.
    pub begins: u64,
    /// Exclusive end minute.
    pub ends: u64,
}

impl CalendarEventDefinition {
    /// Returns whether the player has discovered this activity.
    #[must_use]
    pub fn is_known(&self, state: &GameState) -> bool {
        self.known_when
            .as_ref()
            .is_none_or(|flag| flag.matches(state))
    }

    /// Resolves this activity on a zero-based elapsed day.
    ///
    /// # Errors
    /// Returns an error for invalid times or an overflowing date.
    pub fn occurrence_on(&self, day: u64) -> Result<Option<ActivityOccurrence>, SimulationError> {
        if self.start_minute >= 1440 || self.duration_minutes == 0 {
            return Err(SimulationError::InvalidTime);
        }
        if !self.weekdays.contains(&Weekday::from_day(day)) && !self.specific_days.contains(&day) {
            return Ok(None);
        }
        let begins = day
            .checked_mul(1440)
            .and_then(|base| base.checked_add(u64::from(self.start_minute)))
            .ok_or(SimulationError::DateOverflow)?;
        let ends = begins
            .checked_add(u64::from(self.duration_minutes))
            .ok_or(SimulationError::DateOverflow)?;
        Ok(Some(ActivityOccurrence {
            definition: self.id.clone(),
            begins,
            ends,
        }))
    }
}
