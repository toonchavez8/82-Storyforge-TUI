//! Persistent living-world state, planning, and replay-checked transitions.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use super::resources::{ResourceEvent, ResourceNodeDefinition, ResourceNodeState};
use super::{
    ActivityOccurrence, CalendarEventDefinition, NpcScheduleDefinition, RestockState, RumorCatalog,
    RumorEvent, RumorState, ScheduleOverride, ShopHoursDefinition, ShopRestockDefinition,
    SimulationError, resolve_npc_location, resources, rumors,
};
use crate::{ContentId, GameState, WorldClock};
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
