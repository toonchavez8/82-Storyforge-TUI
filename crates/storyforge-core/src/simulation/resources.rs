//! Gatherable resources and their clock-based replenishment.

use serde::{Deserialize, Serialize};

use super::{RestockPolicy, RestockState};
use crate::{ContentId, GameState, InventoryRules, WorldClock};

/// An authored resource node at a world location.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ResourceNodeDefinition {
    /// Stable node identifier.
    pub id: ContentId,
    /// Player-facing name.
    pub title: String,
    /// Location required to gather.
    pub location: ContentId,
    /// Stackable item awarded by gathering.
    pub item: ContentId,
    /// Maximum available quantity.
    pub capacity: u32,
    /// Quantity available before the first interaction.
    pub initial_quantity: u32,
    /// Maximum quantity gathered in one action.
    pub harvest_quantity: u32,
    /// Quantity restored at each due boundary.
    pub restock_amount: u32,
    /// Shared-clock replenishment policy.
    pub policy: RestockPolicy,
}

/// Persistent progress for a resource node.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ResourceNodeState {
    /// Remaining quantity.
    pub remaining: u32,
    /// Last replenishment boundary.
    pub restock: RestockState,
}

impl ResourceNodeDefinition {
    /// Returns saved stock or the authored initial stock.
    #[must_use]
    pub fn stock(&self, state: &GameState) -> ResourceNodeState {
        state
            .living_world
            .resources
            .get(&self.id)
            .cloned()
            .unwrap_or(ResourceNodeState {
                remaining: self.initial_quantity,
                restock: RestockState::default(),
            })
    }
}

/// A replayable resource change.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum ResourceEvent {
    /// An inventory award and the corresponding stock reduction.
    Gathered {
        /// Node and item rules used for the action.
        definition: ResourceNodeDefinition,
        /// Stock before gathering.
        previous: ResourceNodeState,
        /// Stock after gathering.
        current: ResourceNodeState,
        /// Quantity added to inventory.
        quantity: u32,
    },
    /// One or more replenishment boundaries were crossed.
    Restocked {
        /// Node and policy used for replenishment.
        definition: ResourceNodeDefinition,
        /// Start of the clock advance.
        from: u64,
        /// End of the clock advance.
        to: u64,
        /// Stock before replenishment.
        previous: ResourceNodeState,
        /// Stock after replenishment.
        current: ResourceNodeState,
    },
}

pub(crate) fn plan_gather(
    state: &GameState,
    definition: &ResourceNodeDefinition,
    inventory_rules: &InventoryRules,
) -> Result<ResourceEvent, String> {
    let world = state.world.as_ref().ok_or("the world is unavailable")?;
    if world.current_location != definition.location
        || world.journey.is_some()
        || state
            .combat
            .as_ref()
            .is_some_and(|combat| combat.outcome.is_none())
        || (state.character.is_none() && state.player_character.is_none())
    {
        return Err("this resource is unavailable here".into());
    }
    let previous = definition.stock(state);
    let quantity = previous.remaining.min(definition.harvest_quantity);
    if quantity == 0 {
        return Err("this resource is depleted".into());
    }
    let mut inventory = state.inventory.clone();
    inventory
        .add_stack(definition.item.clone(), quantity, inventory_rules)
        .map_err(|error| error.to_string())?;
    let mut current = previous.clone();
    current.remaining -= quantity;
    Ok(ResourceEvent::Gathered {
        definition: definition.clone(),
        previous,
        current,
        quantity,
    })
}

pub(crate) fn plan_restock(
    state: &GameState,
    definition: &ResourceNodeDefinition,
    from: WorldClock,
    to: WorldClock,
) -> Result<Option<ResourceEvent>, super::SimulationError> {
    let previous = definition.stock(state);
    let Some(due) = definition.policy.due(&previous.restock, from, to, None)? else {
        return Ok(None);
    };
    let added = u64::from(definition.restock_amount).saturating_mul(due.count);
    let remaining = u64::from(previous.remaining)
        .saturating_add(added)
        .min(u64::from(definition.capacity));
    let current = ResourceNodeState {
        remaining: u32::try_from(remaining).unwrap_or(u32::MAX),
        restock: RestockState {
            last_minute: Some(due.last_minute),
            last_phase: None,
        },
    };
    Ok(Some(ResourceEvent::Restocked {
        definition: definition.clone(),
        from: from.total_minutes,
        to: to.total_minutes,
        previous,
        current,
    }))
}

pub(crate) fn apply(state: &mut GameState, event: &ResourceEvent, rules: &InventoryRules) {
    match event {
        ResourceEvent::Gathered {
            definition,
            current,
            quantity,
            ..
        } => {
            if plan_gather(state, definition, rules).as_ref() != Ok(event) {
                return;
            }
            if state
                .inventory
                .add_stack(definition.item.clone(), *quantity, rules)
                .is_ok()
            {
                state
                    .living_world
                    .resources
                    .insert(definition.id.clone(), current.clone());
            }
        }
        ResourceEvent::Restocked {
            definition,
            from,
            to,
            current,
            ..
        } => {
            if state
                .world
                .as_ref()
                .is_some_and(|world| world.clock.total_minutes == *to)
                && plan_restock(
                    state,
                    definition,
                    WorldClock {
                        total_minutes: *from,
                    },
                    WorldClock { total_minutes: *to },
                )
                .ok()
                .flatten()
                .as_ref()
                    == Some(event)
            {
                state
                    .living_world
                    .resources
                    .insert(definition.id.clone(), current.clone());
            }
        }
    }
}
