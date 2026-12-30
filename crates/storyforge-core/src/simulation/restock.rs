//! Shared-clock policies for shop and resource replenishment.

use serde::{Deserialize, Serialize};

use super::{SimulationError, Weekday};
use crate::{ContentId, WorldClock};
/// A policy for replenishing stock or a resource node.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum RestockPolicy {
    /// Never replenish automatically.
    Never,
    /// Replenish at the given minute each day.
    DailyAt {
        /// Minute of day.
        minute: u16,
    },
    /// Replenish on the given weekday and minute.
    Weekly {
        /// Day of the week.
        weekday: Weekday,
        /// Minute of day.
        minute: u16,
    },
    /// Replenish every specified number of days.
    EveryDays {
        /// Number of days between replenishments.
        days: u16,
        /// Minute of day.
        minute: u16,
    },
    /// Replenish when the named world phase becomes active.
    OnWorldPhase {
        /// Phase that triggers replenishment.
        phase: ContentId,
    },
}

/// Last applied replenishment boundary.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct RestockState {
    /// Most recent absolute minute applied.
    pub last_minute: Option<u64>,
    /// Most recently applied world phase.
    pub last_phase: Option<ContentId>,
}

/// The latest boundary and number of replenishments due.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RestockDue {
    /// Most recent due absolute minute.
    pub last_minute: u64,
    /// Number of boundaries crossed since the previous application.
    pub count: u64,
}

/// Replenishment limits for one shop product.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RestockEntry {
    /// Product sold by the shop.
    pub item: ContentId,
    /// Maximum stock supplied by this policy.
    pub target_quantity: u32,
    /// Quantity added at each boundary.
    pub add_per_restock: u32,
}

/// An authored replenishment policy for one shop.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ShopRestockDefinition {
    /// Shop to replenish.
    pub shop: ContentId,
    /// Shared clock policy.
    pub policy: RestockPolicy,
    /// Products governed by the policy.
    pub entries: Vec<RestockEntry>,
}

/// One weekly opening window. Windows do not cross midnight.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WeeklyHours {
    /// Days on which the shop opens.
    pub weekdays: Vec<Weekday>,
    /// Inclusive minute of day.
    pub opens: u16,
    /// Exclusive minute of day, up to 1440.
    pub closes: u16,
}

impl WeeklyHours {
    /// Tests whether this window includes the given world minute.
    #[must_use]
    pub fn includes(&self, clock: WorldClock) -> bool {
        self.weekdays
            .contains(&Weekday::from_day(clock.total_minutes / 1440))
            && (self.opens..self.closes).contains(&clock.minute_of_day())
    }
}

/// Opening hours for one campaign shop.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ShopHoursDefinition {
    /// Shop governed by these hours.
    pub shop: ContentId,
    /// Weekly opening windows.
    pub windows: Vec<WeeklyHours>,
}

impl RestockPolicy {
    /// Computes due boundaries arithmetically, even after a long time skip.
    ///
    /// # Errors
    /// Returns an error for an invalid minute, interval, or backward clock.
    pub fn due(
        &self,
        state: &RestockState,
        from: WorldClock,
        to: WorldClock,
        phase: Option<&ContentId>,
    ) -> Result<Option<RestockDue>, SimulationError> {
        let from = from.total_minutes;
        let to = to.total_minutes;
        if to < from {
            return Err(SimulationError::BackwardTime);
        }
        let (period, offset) = match self {
            Self::Never => return Ok(None),
            Self::OnWorldPhase { phase: expected } => {
                return Ok((to > from
                    && phase == Some(expected)
                    && state.last_phase.as_ref() != phase)
                    .then_some(RestockDue {
                        last_minute: to,
                        count: 1,
                    }));
            }
            Self::DailyAt { minute } => (1440, *minute),
            Self::Weekly { minute, .. } => (7 * 1440, *minute),
            Self::EveryDays { days, minute } => (u64::from(*days) * 1440, *minute),
        };
        if period == 0 || offset >= 1440 {
            return Err(SimulationError::InvalidTime);
        }
        let offset = u64::from(offset)
            + match self {
                Self::Weekly { weekday, .. } => weekday.offset() * 1440,
                _ => 0,
            };
        let start = state.last_minute.map_or(from, |last| last.max(from));
        if to < offset || to <= start {
            return Ok(None);
        }
        let first = if start < offset {
            0
        } else {
            (start - offset) / period + 1
        };
        let last = (to - offset) / period;
        if last < first {
            return Ok(None);
        }
        Ok(Some(RestockDue {
            last_minute: offset + last * period,
            count: last - first + 1,
        }))
    }
}
