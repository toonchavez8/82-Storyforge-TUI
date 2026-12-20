//! Deterministic calendar, schedule, and restock calculations on the world clock.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use crate::{ContentId, GameState, WorldClock};

mod resources;
mod rumors;
pub(crate) use resources::plan_gather;
pub use resources::{ResourceEvent, ResourceNodeDefinition, ResourceNodeState};
pub use rumors::{
    RumorCatalog, RumorConfidence, RumorDefinition, RumorEvent, RumorEvidence, RumorKnowledge,
    RumorSeed, RumorState, RumorVariant,
};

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

fn resolve_npc_location_at(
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

/// Optional living-world content for a campaign.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct LivingWorldDefinition {
    /// Weekly actor locations.
    #[serde(default)]
    pub schedules: Vec<NpcScheduleDefinition>,
    /// Recurring school activities.
    #[serde(default)]
    pub calendar: Vec<CalendarEventDefinition>,
    /// Shop replenishment policies.
    #[serde(default)]
    pub restocks: Vec<ShopRestockDefinition>,
    /// Optional opening hours for shops. Shops without hours remain open.
    #[serde(default)]
    pub shop_hours: Vec<ShopHoursDefinition>,
    /// Gatherable resources.
    #[serde(default)]
    pub resources: Vec<ResourceNodeDefinition>,
    /// Scheduled reports and their sources.
    #[serde(default)]
    pub rumors: RumorCatalog,
}

/// Persistent progress for the optional living-world systems.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct LivingWorldState {
    /// Last applied boundary for each shop.
    pub restocks: BTreeMap<ContentId, RestockState>,
    /// Active calendar occurrences, keyed by activity ID.
    pub active: BTreeMap<ContentId, ActivityOccurrence>,
    /// Activities completed at least once.
    pub completed: BTreeSet<ContentId>,
    /// Temporary actor location overrides.
    pub overrides: BTreeMap<ContentId, ScheduleOverride>,
    /// Stock and replenishment cursors for accessed resource nodes.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub resources: BTreeMap<ContentId, ResourceNodeState>,
    /// Knowledge gained through scheduled meetings and conversations.
    #[serde(default, skip_serializing_if = "RumorState::is_empty")]
    pub rumors: RumorState,
}

impl LivingWorldState {
    /// Returns whether the save can omit living-world progress.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.restocks.is_empty()
            && self.active.is_empty()
            && self.completed.is_empty()
            && self.overrides.is_empty()
            && self.resources.is_empty()
            && self.rumors.is_empty()
    }
}

/// One product's stock change at a replenishment boundary.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StockChange {
    /// Product identifier.
    pub item: ContentId,
    /// Stock before replenishment.
    pub previous: u32,
    /// Stock after replenishment.
    pub current: u32,
    /// Number of individual boundaries that changed this product.
    pub revisions: u64,
}

/// A replayable living-world transition.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum LivingWorldEvent {
    /// A calendar occurrence began.
    CalendarActivityBegan(ActivityOccurrence),
    /// A calendar occurrence ended.
    CalendarActivityEnded(ActivityOccurrence),
    /// A gatherable resource changed.
    Resource(Box<ResourceEvent>),
    /// A report was introduced, shared, heard, or disproved.
    Rumor(Box<RumorEvent>),
    /// A shop was evaluated at one or more replenishment boundaries.
    ShopRestocked {
        /// Policy used to calculate the transition.
        definition: ShopRestockDefinition,
        /// Start of the clock advance.
        from: u64,
        /// End of the clock advance.
        to: u64,
        /// Previous cursor.
        previous: RestockState,
        /// New cursor.
        current: RestockState,
        /// Changes to apply atomically.
        changes: Vec<StockChange>,
    },
}

fn stock_changes(
    state: &GameState,
    definition: &ShopRestockDefinition,
    count: u64,
) -> Option<Vec<StockChange>> {
    let shop = state.shops.get(&definition.shop)?;
    let mut changes = Vec::new();
    for entry in &definition.entries {
        let previous = shop.stock(&entry.item)?;
        let added = u64::from(entry.add_per_restock).saturating_mul(count);
        let current = u64::from(previous)
            .saturating_add(added)
            .min(u64::from(entry.target_quantity))
            .max(u64::from(previous));
        let current = u32::try_from(current).unwrap_or(u32::MAX);
        if current != previous {
            let needed = u64::from(entry.target_quantity - previous)
                .div_ceil(u64::from(entry.add_per_restock));
            changes.push(StockChange {
                item: entry.item.clone(),
                previous,
                current,
                revisions: count.min(needed),
            });
        }
    }
    Some(changes)
}

impl LivingWorldDefinition {
    /// Returns whether a scheduled actor is at the player's current location.
    ///
    /// Actors without a schedule retain their scene-based availability.
    #[must_use]
    pub fn actor_present(&self, state: &GameState, actor: &ContentId) -> bool {
        let Some(schedule) = self.schedules.iter().find(|entry| &entry.actor == actor) else {
            return true;
        };
        state.world.as_ref().is_some_and(|world| {
            world.journey.is_none()
                && resolve_npc_location(schedule, state.living_world.overrides.get(actor), state)
                    == world.current_location
        })
    }

    /// Lists calendar occurrences beginning within a bounded planning horizon.
    ///
    /// # Errors
    /// Returns an error for invalid dates or horizons longer than ten years.
    pub fn upcoming(
        &self,
        clock: WorldClock,
        horizon: u64,
    ) -> Result<Vec<ActivityOccurrence>, SimulationError> {
        if horizon > 3660 * 1440 {
            return Err(SimulationError::BoundaryLimit);
        }
        let end = clock
            .total_minutes
            .checked_add(horizon)
            .ok_or(SimulationError::DateOverflow)?;
        let mut occurrences = Vec::new();
        for event in &self.calendar {
            for day in clock.total_minutes / 1440..=end / 1440 {
                if let Some(occurrence) = event.occurrence_on(day)?
                    && (clock.total_minutes..=end).contains(&occurrence.begins)
                {
                    occurrences.push(occurrence);
                }
            }
        }
        occurrences.sort_by(|a, b| {
            a.begins
                .cmp(&b.begins)
                .then(a.definition.cmp(&b.definition))
        });
        Ok(occurrences)
    }

    /// Plans clock-driven changes in stable chronological order.
    ///
    /// # Errors
    /// Returns an error for invalid times or excessively large time jumps.
    pub fn plan(
        &self,
        state: &GameState,
        from: WorldClock,
        to: WorldClock,
    ) -> Result<Vec<LivingWorldEvent>, SimulationError> {
        if to.total_minutes < from.total_minutes {
            return Err(SimulationError::BackwardTime);
        }
        let first = from.total_minutes / 1440;
        let last = to.total_minutes / 1440;
        if last - first > 3660 {
            return Err(SimulationError::BoundaryLimit);
        }
        let mut calendar = Vec::new();
        for event in &self.calendar {
            let lookback = u64::from(event.duration_minutes).div_ceil(1440);
            for day in first.saturating_sub(lookback)..=last {
                if let Some(occurrence) = event.occurrence_on(day)? {
                    if occurrence.begins > from.total_minutes
                        && occurrence.begins <= to.total_minutes
                    {
                        calendar.push((occurrence.begins, 1_u8, occurrence.clone()));
                    }
                    if occurrence.ends > from.total_minutes && occurrence.ends <= to.total_minutes {
                        calendar.push((occurrence.ends, 0_u8, occurrence));
                    }
                }
            }
        }
        calendar.sort_by(|a, b| {
            a.0.cmp(&b.0)
                .then(a.1.cmp(&b.1))
                .then(a.2.definition.cmp(&b.2.definition))
        });
        let mut events: Vec<_> = calendar
            .into_iter()
            .map(|(_, kind, occurrence)| {
                if kind == 0 {
                    LivingWorldEvent::CalendarActivityEnded(occurrence)
                } else {
                    LivingWorldEvent::CalendarActivityBegan(occurrence)
                }
            })
            .collect();
        for definition in &self.restocks {
            let previous = state
                .living_world
                .restocks
                .get(&definition.shop)
                .cloned()
                .unwrap_or_default();
            if let Some(due) = definition.policy.due(&previous, from, to, None)?
                && let Some(changes) = stock_changes(state, definition, due.count)
            {
                let current = RestockState {
                    last_minute: Some(due.last_minute),
                    last_phase: None,
                };
                events.push(LivingWorldEvent::ShopRestocked {
                    definition: definition.clone(),
                    from: from.total_minutes,
                    to: to.total_minutes,
                    previous,
                    current,
                    changes,
                });
            }
        }
        for definition in &self.resources {
            if let Some(event) = resources::plan_restock(state, definition, from, to)? {
                events.push(LivingWorldEvent::Resource(Box::new(event)));
            }
        }
        events.extend(
            self.rumors
                .plan_boundaries(self, state, from, to)
                .into_iter()
                .map(|event| LivingWorldEvent::Rumor(Box::new(event))),
        );
        Ok(events)
    }
}

/// Applies an event only when its prior state and calculation still match.
pub(crate) fn apply_event(
    state: &mut GameState,
    event: &LivingWorldEvent,
    inventory_rules: &crate::InventoryRules,
) {
    match event {
        LivingWorldEvent::Resource(event) => resources::apply(state, event, inventory_rules),
        LivingWorldEvent::Rumor(event) => rumors::apply(state, event),
        LivingWorldEvent::CalendarActivityBegan(occurrence) => {
            if state
                .world
                .as_ref()
                .is_some_and(|world| world.clock.total_minutes >= occurrence.begins)
                && !state
                    .living_world
                    .active
                    .contains_key(&occurrence.definition)
            {
                state
                    .living_world
                    .active
                    .insert(occurrence.definition.clone(), occurrence.clone());
            }
        }
        LivingWorldEvent::CalendarActivityEnded(occurrence) => {
            if state
                .world
                .as_ref()
                .is_some_and(|world| world.clock.total_minutes >= occurrence.ends)
                && state.living_world.active.get(&occurrence.definition) == Some(occurrence)
            {
                state.living_world.active.remove(&occurrence.definition);
                state
                    .living_world
                    .completed
                    .insert(occurrence.definition.clone());
            }
        }
        LivingWorldEvent::ShopRestocked {
            definition,
            from,
            to,
            previous,
            current,
            changes,
        } => {
            let from_clock = WorldClock {
                total_minutes: *from,
            };
            let to_clock = WorldClock { total_minutes: *to };
            if !state
                .world
                .as_ref()
                .is_some_and(|world| world.clock == to_clock)
                || state
                    .living_world
                    .restocks
                    .get(&definition.shop)
                    .cloned()
                    .unwrap_or_default()
                    != *previous
            {
                return;
            }
            let Ok(Some(due)) = definition.policy.due(previous, from_clock, to_clock, None) else {
                return;
            };
            if current.last_minute != Some(due.last_minute)
                || current.last_phase.is_some()
                || stock_changes(state, definition, due.count).as_ref() != Some(changes)
            {
                return;
            }
            let Some(mut shop) = state.shops.get(&definition.shop).cloned() else {
                return;
            };
            for change in changes {
                if shop
                    .replenish_stock(&change.item, change.current, change.revisions)
                    .is_err()
                {
                    return;
                }
            }
            state.shops.insert(definition.shop.clone(), shop);
            state
                .living_world
                .restocks
                .insert(definition.shop.clone(), current.clone());
        }
    }
}

/// Errors in authored times or a forward simulation request.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum SimulationError {
    /// A minute or duration is invalid.
    #[error("invalid calendar minute or interval")]
    InvalidTime,
    /// An absolute date cannot be represented.
    #[error("calendar date overflow")]
    DateOverflow,
    /// Time cannot move backward.
    #[error("simulation cannot move backward")]
    BackwardTime,
    /// A request crossed more boundaries than allowed.
    #[error("simulation boundary limit exceeded")]
    BoundaryLimit,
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

/// Ordered categories for simultaneous world boundaries.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SimulationBoundaryKind {
    /// Quest deadline.
    QuestDeadline,
    /// World phase change.
    WorldPhase,
    /// Calendar activity.
    CalendarActivity,
    /// NPC schedule change.
    NpcSchedule,
    /// Stock replenishment.
    Restock,
    /// Ambient event.
    Ambient,
}

/// A candidate boundary on the shared clock.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct SimulationBoundary {
    /// Absolute world minute.
    pub minute: u64,
    /// Priority within the minute.
    pub kind: SimulationBoundaryKind,
    /// Stable tie-breaking identifier.
    pub id: ContentId,
}

/// Orders unique boundaries in the half-open interval after `from` through `to`.
///
/// # Errors
/// Returns an error when time moves backward or the result exceeds the limit.
pub fn process_due_boundaries(
    candidates: &[SimulationBoundary],
    from: WorldClock,
    to: WorldClock,
    limit: usize,
) -> Result<Vec<SimulationBoundary>, SimulationError> {
    if to.total_minutes < from.total_minutes {
        return Err(SimulationError::BackwardTime);
    }
    let mut due: Vec<_> = candidates
        .iter()
        .filter(|entry| entry.minute > from.total_minutes && entry.minute <= to.total_minutes)
        .cloned()
        .collect();
    due.sort();
    due.dedup();
    if due.len() > limit {
        return Err(SimulationError::BoundaryLimit);
    }
    Ok(due)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::WorldState;

    fn id(value: &str) -> ContentId {
        ContentId::new(value).unwrap()
    }
    fn clock(total_minutes: u64) -> WorldClock {
        WorldClock { total_minutes }
    }

    #[test]
    fn schedules_resolve_ties_and_exclusive_overrides() {
        let mut state = GameState::new(id("test.scene"));
        let mut world = WorldState::new(id("test.hall"), true, vec![]);
        world.clock = clock(600);
        state.world = Some(world);
        let slot = |name: &str, location: &str| NpcScheduleSlot {
            id: name.into(),
            weekdays: vec![Weekday::Monday],
            start_minute: 540,
            end_minute: 660,
            location: id(location),
            priority: 1,
            conditions: vec![],
        };
        let schedule = NpcScheduleDefinition {
            actor: id("test.actor"),
            default_location: id("test.home"),
            slots: vec![slot("b", "test.b"), slot("a", "test.a")],
            known_when: None,
        };
        assert_eq!(resolve_npc_location(&schedule, None, &state), id("test.a"));
        let override_ = ScheduleOverride {
            location: id("test.infirmary"),
            begins: 600,
            ends: 601,
            reason: id("test.reason"),
        };
        assert_eq!(
            resolve_npc_location(&schedule, Some(&override_), &state),
            id("test.infirmary")
        );
        state.world.as_mut().unwrap().clock = clock(601);
        assert_eq!(
            resolve_npc_location(&schedule, Some(&override_), &state),
            id("test.a")
        );
        state.world.as_mut().unwrap().clock = clock(660);
        assert_eq!(
            resolve_npc_location(&schedule, None, &state),
            id("test.home")
        );
    }

    #[test]
    fn planner_respects_discovery_and_finds_actual_location_changes() {
        let mut state = GameState::new(id("test.scene"));
        state.world = Some(WorldState::new(id("test.hall"), true, vec![]));
        let schedule = NpcScheduleDefinition {
            actor: id("test.actor"),
            default_location: id("test.hall"),
            slots: vec![NpcScheduleSlot {
                id: "lesson".into(),
                weekdays: vec![Weekday::Monday],
                start_minute: 540,
                end_minute: 660,
                location: id("test.garden"),
                priority: 1,
                conditions: vec![],
            }],
            known_when: Some(ScheduleCondition {
                flag: "met-clerk".into(),
                value: 1,
            }),
        };
        assert!(!schedule.is_known(&state));
        state.flags.insert("met-clerk".into(), 1);
        assert!(schedule.is_known(&state));
        assert_eq!(
            next_npc_location_change(&schedule, None, &state, clock(539)),
            Some((clock(540), id("test.garden")))
        );
        assert_eq!(
            next_npc_location_change(&schedule, None, &state, clock(540)),
            Some((clock(660), id("test.hall")))
        );
    }

    #[test]
    fn shop_hours_use_exclusive_closing_and_wrap_the_week() {
        let shop = crate::Shop::new(id("test.shop")).with_opening_hours(vec![WeeklyHours {
            weekdays: vec![Weekday::Monday],
            opens: 480,
            closes: 1080,
        }]);
        assert!(!shop.is_open(clock(479)));
        assert!(shop.is_open(clock(480)));
        assert!(!shop.is_open(clock(1080)));
        assert_eq!(shop.next_open(clock(1080)), Some(clock(7 * 1440 + 480)));
    }

    #[test]
    fn restock_skips_days_and_never_repeats_a_boundary() {
        let policy = RestockPolicy::DailyAt { minute: 480 };
        let due = policy
            .due(
                &RestockState::default(),
                clock(479),
                clock(7 * 1440 + 480),
                None,
            )
            .unwrap()
            .unwrap();
        assert_eq!(
            due,
            RestockDue {
                last_minute: 7 * 1440 + 480,
                count: 8
            }
        );
        let state = RestockState {
            last_minute: Some(due.last_minute),
            last_phase: None,
        };
        assert_eq!(
            policy
                .due(&state, clock(479), clock(due.last_minute), None)
                .unwrap(),
            None
        );
        assert_eq!(
            policy.due(&state, clock(1), clock(0), None),
            Err(SimulationError::BackwardTime)
        );
        assert_eq!(
            RestockPolicy::EveryDays { days: 0, minute: 0 }.due(&state, clock(0), clock(1), None),
            Err(SimulationError::InvalidTime)
        );
    }

    #[test]
    fn weekly_calendar_and_boundary_order_are_stable() {
        let event = CalendarEventDefinition {
            id: id("test.class"),
            title: "Class".into(),
            kind: SchoolActivityKind::Class,
            weekdays: vec![Weekday::Tuesday],
            specific_days: vec![],
            start_minute: 1430,
            duration_minutes: 30,
            location: id("test.hall"),
            scene: None,
            known_when: None,
        };
        assert_eq!(event.occurrence_on(0).unwrap(), None);
        assert_eq!(event.occurrence_on(1).unwrap().unwrap().ends, 2 * 1440 + 20);
        let weekly = RestockPolicy::Weekly {
            weekday: Weekday::Tuesday,
            minute: 60,
        };
        assert_eq!(
            weekly
                .due(
                    &RestockState::default(),
                    clock(0),
                    clock(8 * 1440 + 60),
                    None
                )
                .unwrap()
                .unwrap()
                .count,
            2
        );
        let a = SimulationBoundary {
            minute: 10,
            kind: SimulationBoundaryKind::Restock,
            id: id("test.a"),
        };
        let b = SimulationBoundary {
            minute: 10,
            kind: SimulationBoundaryKind::QuestDeadline,
            id: id("test.b"),
        };
        assert_eq!(
            process_due_boundaries(&[a.clone(), b.clone(), a.clone()], clock(0), clock(10), 2)
                .unwrap(),
            [b, a]
        );
    }

    #[test]
    fn time_skips_and_resumes_preserve_stock_and_calendar_state() {
        use crate::{Money, PriceModifiers, Shop};

        let shop_id = id("test.shop");
        let item = id("test.item");
        let mut shop = Shop::new(shop_id.clone());
        shop.define_product(item.clone(), 0, Money::ZERO, PriceModifiers::default())
            .unwrap();
        let mut initial = GameState::new(id("test.scene"));
        initial.world = Some(WorldState::new(id("test.hall"), true, vec![]));
        initial.shops.insert(shop_id.clone(), shop);
        let rules = LivingWorldDefinition {
            rumors: RumorCatalog::default(),
            schedules: vec![],
            shop_hours: vec![],
            resources: vec![],
            calendar: vec![CalendarEventDefinition {
                id: id("test.lesson"),
                title: "Lesson".into(),
                kind: SchoolActivityKind::Class,
                weekdays: vec![Weekday::Monday, Weekday::Wednesday],
                specific_days: vec![],
                start_minute: 540,
                duration_minutes: 60,
                location: id("test.hall"),
                scene: None,
                known_when: None,
            }],
            restocks: vec![ShopRestockDefinition {
                shop: shop_id.clone(),
                policy: RestockPolicy::DailyAt { minute: 480 },
                entries: vec![RestockEntry {
                    item: item.clone(),
                    target_quantity: 5,
                    add_per_restock: 2,
                }],
            }],
        };
        let advance = |state: &mut GameState, minute| {
            let from = state.world.as_ref().unwrap().clock;
            let to = clock(minute);
            state.world.as_mut().unwrap().clock = to;
            for event in rules.plan(state, from, to).unwrap() {
                apply_event(state, &event, &crate::InventoryRules::default());
            }
        };
        let mut skipped = initial.clone();
        advance(&mut skipped, 7 * 1440 + 600);
        let mut stepped = initial;
        for day in 0..=7 {
            advance(&mut stepped, day * 1440 + 600);
            let encoded = ron::to_string(&stepped).unwrap();
            stepped = ron::from_str(&encoded).unwrap();
        }
        assert_eq!(skipped.shops, stepped.shops);
        assert_eq!(skipped.living_world, stepped.living_world);
        assert_eq!(skipped.shops[&shop_id].stock(&item), Some(5));
    }
}
