use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

use crate::{Ability, CombatCondition, ContentId, RollMode};

/// Pace selected when a journey begins.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum TravelPace {
    /// Move quickly and apply the configured check modifiers.
    Fast,
    /// Use the route's ordinary duration.
    #[default]
    Normal,
    /// Travel cautiously at the configured slower rate.
    Slow,
}

impl TravelPace {
    /// Returns whether this is the default pace used by older saves.
    #[must_use]
    pub const fn is_normal(&self) -> bool {
        matches!(self, Self::Normal)
    }

    /// Cycles the available choices in menu order.
    #[must_use]
    pub const fn next(self) -> Self {
        match self {
            Self::Normal => Self::Fast,
            Self::Fast => Self::Slow,
            Self::Slow => Self::Normal,
        }
    }
}

/// Optional rules for travel pace and skill checks.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TravelPaceRules {
    /// Fast duration as a percentage of normal travel time.
    pub fast_time_percent: u16,
    /// Slow duration as a percentage of normal travel time.
    pub slow_time_percent: u16,
    /// Skill used for passive observation while traveling.
    pub perception_skill: ContentId,
    /// Penalty to passive Perception at a fast pace, or zero when using check modifiers.
    pub fast_passive_penalty: u8,
    /// Optional advantage or disadvantage on skill checks at particular paces.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub check_modifiers: Vec<TravelPaceCheckModifier>,
}

/// A skill check modifier that applies while traveling at a particular pace.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TravelPaceCheckModifier {
    /// Pace at which the modifier applies.
    pub pace: TravelPace,
    /// Ability used for the check.
    pub ability: Ability,
    /// Skills affected by this modifier.
    pub skills: Vec<ContentId>,
    /// Advantage or disadvantage on matching checks.
    pub mode: RollMode,
}

impl TravelPaceRules {
    /// Calculates the duration of one route segment after regional modifiers.
    #[must_use]
    pub fn minutes_per_segment(&self, pace: TravelPace, regional_percent: u16) -> u16 {
        let normal = u32::from(regional_percent) * 60 / 100;
        let pace_percent = match pace {
            TravelPace::Fast => self.fast_time_percent,
            TravelPace::Normal => 100,
            TravelPace::Slow => self.slow_time_percent,
        };
        u16::try_from((normal * u32::from(pace_percent) / 100).max(1)).unwrap_or(u16::MAX)
    }
}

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
    /// Whether difficult terrain doubles ordinary travel time on this route.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub difficult_terrain: bool,
}

/// Runtime journey state persisted while travel is in progress.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct JourneyState {
    /// Authored route setup.
    pub setup: JourneySetup,
    /// Pace selected at departure. Older journeys use the normal pace.
    #[serde(default, skip_serializing_if = "TravelPace::is_normal")]
    pub pace: TravelPace,
    /// Regional duration captured at departure. Older journeys use sixty minutes.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub minutes_per_segment: Option<u16>,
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

/// A solar boundary on the campaign calendar.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SolarEvent {
    /// The sun rises.
    Sunrise,
    /// The sun sets.
    Sunset,
}

/// The next solar boundary and its distance from the current clock.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SolarEventTiming {
    /// The next boundary.
    pub event: SolarEvent,
    /// Whole world minutes until the boundary.
    pub minutes_until: u16,
}

/// Direction information available to a character with the appropriate feature.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DirectionKnowledge {
    /// None when the campaign has no configured solar boundaries.
    pub next_solar_event: Option<SolarEventTiming>,
}

/// Campaign-authored timing for recurring full-moon nights.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct LunarCycle {
    /// Number of days in one cycle.
    pub cycle_days: u16,
    /// Zero-based day within the cycle whose sunset starts the full-moon night.
    pub full_moon_day: u16,
    /// Minute of the day at sunset.
    pub sunset_minute: u16,
    /// Minute of the following day at sunrise.
    pub sunrise_minute: u16,
}

/// The half-open interval from full-moon sunset to the following sunrise.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FullMoonNight {
    /// First minute of the night, inclusive.
    pub begins: WorldClock,
    /// First minute after the night, exclusive.
    pub ends: WorldClock,
}

impl LunarCycle {
    /// Whether the cycle and daylight boundaries are usable.
    #[must_use]
    pub const fn is_valid(self) -> bool {
        self.cycle_days > 0
            && self.full_moon_day < self.cycle_days
            && self.sunrise_minute < self.sunset_minute
            && self.sunset_minute < 1_440
    }

    /// Returns the next sunrise or sunset strictly after the current minute.
    #[must_use]
    pub fn next_solar_event(self, clock: WorldClock) -> Option<SolarEventTiming> {
        if !self.is_valid() {
            return None;
        }
        let minute = clock.minute_of_day();
        let (event, minutes_until) = if minute < self.sunrise_minute {
            (SolarEvent::Sunrise, self.sunrise_minute - minute)
        } else if minute < self.sunset_minute {
            (SolarEvent::Sunset, self.sunset_minute - minute)
        } else {
            (SolarEvent::Sunrise, 1_440 - minute + self.sunrise_minute)
        };
        Some(SolarEventTiming {
            event,
            minutes_until,
        })
    }

    /// Returns the current or next full-moon night, if representable.
    #[must_use]
    pub fn full_moon_night(self, clock: WorldClock) -> Option<FullMoonNight> {
        if !self.is_valid() {
            return None;
        }
        let day = clock.total_minutes / 1_440;
        let minute = clock.minute_of_day();
        let cycle = u64::from(self.cycle_days);
        let full = u64::from(self.full_moon_day);
        let start_day = if minute < self.sunrise_minute
            && day
                .checked_sub(1)
                .is_some_and(|previous| previous % cycle == full)
        {
            day - 1
        } else {
            let offset = (full + cycle - day % cycle) % cycle;
            day.checked_add(offset)?
        };
        let begins = start_day
            .checked_mul(1_440)?
            .checked_add(u64::from(self.sunset_minute))?;
        let ends = start_day
            .checked_add(1)?
            .checked_mul(1_440)?
            .checked_add(u64::from(self.sunrise_minute))?;
        Some(FullMoonNight {
            begins: WorldClock {
                total_minutes: begins,
            },
            ends: WorldClock {
                total_minutes: ends,
            },
        })
    }

    /// Whether the given minute falls between full-moon sunset and sunrise.
    #[must_use]
    pub fn is_full_moon_night(self, clock: WorldClock) -> bool {
        self.full_moon_night(clock).is_some_and(|night| {
            night.begins.total_minutes <= clock.total_minutes
                && clock.total_minutes < night.ends.total_minutes
        })
    }

    /// Whether recovery has begun and the transformation day plus the given
    /// number of following calendar days have not yet ended.
    #[must_use]
    pub fn is_recovery_day(self, clock: WorldClock, days_after: u8) -> bool {
        if !self.is_valid() {
            return false;
        }
        let day = clock.total_minutes / 1_440;
        let cycle = u64::from(self.cycle_days);
        let offset = (day % cycle + cycle - u64::from(self.full_moon_day)) % cycle;
        let Some(mut start_day) = day.checked_sub(offset) else {
            return false;
        };
        if offset == 0 && clock.minute_of_day() < self.sunset_minute {
            let Some(previous) = start_day.checked_sub(cycle) else {
                return false;
            };
            start_day = previous;
        }
        day - start_day <= u64::from(days_after)
    }
}

/// Authoritative world state saved with the game aggregate.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WorldState {
    /// Current location outside travel.
    pub current_location: ContentId,
    /// Authoritative in-game clock.
    pub clock: WorldClock,
    /// Optional campaign calendar for recurring full-moon nights.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lunar_cycle: Option<LunarCycle>,
    /// Active journey, if any.
    pub journey: Option<JourneyState>,
    /// Whether the current location permits rest.
    pub can_rest: bool,
    /// Authored clock hooks.
    pub schedules: Vec<ScheduleHookSetup>,
    /// Hooks that already fired.
    pub triggered_schedules: BTreeSet<ContentId>,
    /// Timed conditions carried between encounters and aged by world time.
    ///
    /// Combat rounds are six seconds, so one advanced world minute removes
    /// ten rounds from each finite condition. Conditions move into an active
    /// duel and return when it ends, keeping one duration for both timelines.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub timed_conditions: Vec<CombatCondition>,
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
            lunar_cycle: None,
            journey: None,
            can_rest,
            schedules,
            triggered_schedules: BTreeSet::new(),
            timed_conditions: Vec::new(),
            last_travel_event: None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{LunarCycle, WorldClock, WorldState};
    use crate::ContentId;
    use std::collections::BTreeSet;

    #[test]
    fn legacy_journeys_default_to_normal_pace() {
        let id = |name| ContentId::new(name).unwrap();
        let journey = super::JourneyState {
            setup: super::JourneySetup {
                route_id: id("test.route"),
                from: id("test.start"),
                to: id("test.end"),
                distance: 1,
                event_slots: Vec::new(),
                destination_can_rest: true,
                difficult_terrain: false,
            },
            pace: super::TravelPace::Normal,
            minutes_per_segment: None,
            progress: 0,
            planned_events: vec![None],
            triggered_events: BTreeSet::new(),
        };
        let encoded = ron::to_string(&journey).unwrap();
        assert!(!encoded.contains("pace:"));
        let restored: super::JourneyState = ron::from_str(&encoded).unwrap();
        assert_eq!(restored.pace, super::TravelPace::Normal);
    }

    #[test]
    fn full_moon_windows_include_sunset_and_exclude_sunrise() {
        let cycle = LunarCycle {
            cycle_days: 28,
            full_moon_day: 0,
            sunset_minute: 1_080,
            sunrise_minute: 360,
        };
        let clock = |total_minutes| WorldClock { total_minutes };
        for (minute, active) in [
            (0, false),
            (1079, false),
            (1080, true),
            (1439, true),
            (1440, true),
            (1799, true),
            (1800, false),
            (28 * 1440 + 1080, true),
        ] {
            assert_eq!(
                cycle.is_full_moon_night(clock(minute)),
                active,
                "minute {minute}"
            );
        }
        let next = cycle.full_moon_night(clock(1800)).unwrap();
        assert_eq!(next.begins, clock(28 * 1440 + 1080));
        assert_eq!(next.ends, clock(29 * 1440 + 360));
        let current = cycle.full_moon_night(clock(1440)).unwrap();
        assert_eq!(current.begins, clock(1080));
        assert_eq!(current.ends, clock(1800));
    }

    #[test]
    fn lunar_recovery_ends_after_the_third_following_day() {
        let cycle = LunarCycle {
            cycle_days: 28,
            full_moon_day: 0,
            sunset_minute: 1080,
            sunrise_minute: 360,
        };
        for (minute, active) in [
            (1079, false),
            (1080, true),
            (1800, true),
            (4 * 1440 - 1, true),
            (4 * 1440, false),
            (28 * 1440 + 1079, false),
            (28 * 1440 + 1080, true),
        ] {
            assert_eq!(
                cycle.is_recovery_day(
                    WorldClock {
                        total_minutes: minute
                    },
                    3
                ),
                active
            );
        }
        let short = LunarCycle {
            cycle_days: 2,
            ..cycle
        };
        assert!(short.is_recovery_day(
            WorldClock {
                total_minutes: 2 * 1440
            },
            3
        ));
        assert!(!short.is_recovery_day(WorldClock { total_minutes: 0 }, 3));
    }

    #[test]
    fn invalid_or_unrepresentable_lunar_cycles_have_no_window() {
        let cycle = LunarCycle {
            cycle_days: 28,
            full_moon_day: 0,
            sunset_minute: 1080,
            sunrise_minute: 360,
        };
        for invalid in [
            LunarCycle {
                cycle_days: 0,
                ..cycle
            },
            LunarCycle {
                full_moon_day: 28,
                ..cycle
            },
            LunarCycle {
                sunset_minute: 1440,
                ..cycle
            },
            LunarCycle {
                sunrise_minute: 1080,
                ..cycle
            },
        ] {
            assert!(!invalid.is_valid());
            assert!(
                invalid
                    .full_moon_night(WorldClock { total_minutes: 0 })
                    .is_none()
            );
        }
        assert!(
            cycle
                .full_moon_night(WorldClock {
                    total_minutes: u64::MAX
                })
                .is_none()
        );
    }

    #[test]
    fn solar_boundaries_follow_the_clock_across_midnight() {
        let cycle = LunarCycle {
            cycle_days: 28,
            full_moon_day: 0,
            sunrise_minute: 360,
            sunset_minute: 1_080,
        };
        for (minute, event, minutes_until) in [
            (0, super::SolarEvent::Sunrise, 360),
            (359, super::SolarEvent::Sunrise, 1),
            (360, super::SolarEvent::Sunset, 720),
            (1_079, super::SolarEvent::Sunset, 1),
            (1_080, super::SolarEvent::Sunrise, 720),
            (1_439, super::SolarEvent::Sunrise, 361),
            (1_440 + 359, super::SolarEvent::Sunrise, 1),
        ] {
            assert_eq!(
                cycle.next_solar_event(WorldClock {
                    total_minutes: minute
                }),
                Some(super::SolarEventTiming {
                    event,
                    minutes_until
                })
            );
        }
        assert!(
            LunarCycle {
                sunset_minute: 300,
                ..cycle
            }
            .next_solar_event(WorldClock { total_minutes: 0 })
            .is_none()
        );
    }

    #[test]
    fn legacy_world_state_defaults_timed_conditions_to_empty() {
        let legacy = WorldState {
            current_location: ContentId::new("test.location.start").unwrap(),
            clock: WorldClock { total_minutes: 15 },
            lunar_cycle: None,
            journey: None,
            can_rest: true,
            schedules: Vec::new(),
            triggered_schedules: BTreeSet::new(),
            timed_conditions: Vec::new(),
            last_travel_event: None,
        };
        let encoded = ron::to_string(&legacy).expect("legacy world state serializes");
        assert!(!encoded.contains("timed_conditions"));

        let decoded: WorldState =
            ron::from_str(&encoded).expect("older world state remains readable");
        assert_eq!(decoded.clock.total_minutes, 15);
        assert!(decoded.timed_conditions.is_empty());
    }
}
