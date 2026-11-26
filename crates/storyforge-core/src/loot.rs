use std::collections::{BTreeMap, BTreeSet};

use rand::RngCore;
use rand::SeedableRng;
use rand_chacha::ChaCha8Rng;
use serde::{Deserialize, Serialize};

use crate::{
    ContentId, EconomyError, GameState, Inventory, InventoryError, InventoryRules, ItemEvent,
    ItemInstanceId, ItemQuality, Money,
};

/// A campaign-authored weighted table of deterministic reward entries.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LootTable {
    /// Stable table identifier.
    pub id: ContentId,
    /// Entries eligible for one weighted roll.
    pub entries: Vec<LootEntry>,
}

impl LootTable {
    /// Creates and validates a weighted loot table.
    ///
    /// # Errors
    ///
    /// Returns an error if the table is empty, contains a zero weight or a
    /// duplicate entry identifier, or its total weight overflows `u64`.
    pub fn new(id: ContentId, entries: Vec<LootEntry>) -> Result<Self, LootError> {
        let table = Self { id, entries };
        table.total_weight()?;
        Ok(table)
    }

    /// Checks table structure and weight totals.
    ///
    /// This remains public because deserialization can construct a table
    /// without calling [`Self::new`]. Content loaders should validate each
    /// deserialized table before making it available to gameplay.
    ///
    /// # Errors
    ///
    /// Returns an error when the table has no entries, a zero weight, a
    /// duplicate entry identifier, or an overflowing total weight.
    pub fn validate(&self) -> Result<(), LootError> {
        self.total_weight().map(|_| ())
    }

    /// Returns a table entry by its stable identifier.
    #[must_use]
    pub fn entry(&self, id: &ContentId) -> Option<&LootEntry> {
        self.entries.iter().find(|entry| &entry.id == id)
    }

    /// Selects one entry from the table using an unbiased seeded random draw.
    ///
    /// The result records the number of underlying `u32` values consumed so
    /// the game event reducer can keep the saved random stream in sync.
    ///
    /// # Errors
    ///
    /// Returns an error if the table is invalid or the random-value counter
    /// overflows while rejecting out-of-range draws.
    pub fn select<R: RngCore>(&self, rng: &mut R) -> Result<LootSelection, LootError> {
        let total_weight = self.total_weight()?;
        let rejection_threshold = 0_u64.wrapping_sub(total_weight) % total_weight;
        let mut random_values_consumed = 0_u64;
        let selection = loop {
            let low = u64::from(rng.next_u32());
            let high = u64::from(rng.next_u32());
            let draw = low | (high << 32);
            random_values_consumed = random_values_consumed
                .checked_add(2)
                .ok_or(LootError::RandomCounterOverflow)?;
            if draw >= rejection_threshold {
                break draw % total_weight;
            }
        };

        let mut upper_bound = 0_u64;
        for entry in &self.entries {
            upper_bound += entry.weight;
            if selection < upper_bound {
                return Ok(LootSelection {
                    table: self.id.clone(),
                    entry: entry.id.clone(),
                    random_values_consumed,
                });
            }
        }

        Err(LootError::InvalidSelection)
    }

    fn total_weight(&self) -> Result<u64, LootError> {
        if self.entries.is_empty() {
            return Err(LootError::EmptyTable(self.id.clone()));
        }

        let mut seen = BTreeSet::new();
        let mut total_weight = 0_u64;
        for entry in &self.entries {
            if entry.weight == 0 {
                return Err(LootError::ZeroWeight(entry.id.clone()));
            }
            if entry.rewards.is_empty() {
                return Err(LootError::EmptyReward(entry.id.clone()));
            }
            for reward in &entry.rewards {
                match reward {
                    LootReward::Stack { item, quantity, .. }
                    | LootReward::Unique { item, quantity, .. }
                        if *quantity == 0 =>
                    {
                        return Err(LootError::ZeroRewardQuantity {
                            entry: entry.id.clone(),
                            item: item.clone(),
                        });
                    }
                    LootReward::Currency { amount } if *amount == Money::ZERO => {
                        return Err(LootError::ZeroCurrencyReward(entry.id.clone()));
                    }
                    LootReward::Stack { .. }
                    | LootReward::Unique { .. }
                    | LootReward::Currency { .. } => {}
                }
            }
            if !seen.insert(entry.id.clone()) {
                return Err(LootError::DuplicateEntry(entry.id.clone()));
            }
            total_weight = total_weight
                .checked_add(entry.weight)
                .ok_or(LootError::WeightOverflow(self.id.clone()))?;
        }
        Ok(total_weight)
    }
}

/// One entry and its relative chance in a [`LootTable`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LootEntry {
    /// Stable entry identifier.
    pub id: ContentId,
    /// Relative selection weight; every entry must have a positive value.
    pub weight: u64,
    /// Exact rewards awarded when this entry is selected.
    pub rewards: Vec<LootReward>,
}

/// One exact reward granted by a loot-table entry.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum LootReward {
    /// Grant one stackable item definition.
    Stack {
        /// Item definition to add.
        item: ContentId,
        /// Number of copies to grant.
        quantity: u32,
        /// Required quest rewards bypass capacity and enter protected quest inventory.
        #[serde(default)]
        required_quest_reward: bool,
    },
    /// Create one or more deterministic unique item instances.
    Unique {
        /// Item definition to instantiate.
        item: ContentId,
        /// Number of unique instances to create.
        quantity: u32,
        /// Charges assigned to each created instance.
        #[serde(default)]
        charges: Option<u16>,
        /// Quality assigned to each created instance.
        quality: ItemQuality,
        /// Required quest rewards bypass capacity and enter protected quest inventory.
        #[serde(default)]
        required_quest_reward: bool,
    },
    /// Add currency in the campaign's smallest unit.
    Currency {
        /// Amount of currency to grant.
        amount: Money,
    },
}

/// A one-time loot source available in a campaign scene.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LootContainer {
    /// Stable identifier tracked in the save after collection.
    pub id: ContentId,
    /// Scene where the loot source can be collected.
    pub scene: ContentId,
    /// Weighted table rolled when the source is collected.
    pub table: ContentId,
}

/// Validated runtime lookup tables for campaign loot sources.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct LootRules {
    tables: BTreeMap<ContentId, LootTable>,
    containers: BTreeMap<ContentId, LootContainer>,
}

impl LootRules {
    /// Builds runtime lookup tables and checks all structural references.
    ///
    /// # Errors
    ///
    /// Returns an error for invalid tables, duplicate identifiers, or a
    /// container that refers to a missing table.
    pub fn new(
        tables: impl IntoIterator<Item = LootTable>,
        containers: impl IntoIterator<Item = LootContainer>,
    ) -> Result<Self, LootError> {
        let mut rules = Self::default();
        for table in tables {
            if rules.tables.contains_key(&table.id) {
                return Err(LootError::DuplicateTable(table.id));
            }
            table.validate()?;
            rules.tables.insert(table.id.clone(), table);
        }
        for container in containers {
            if rules.containers.contains_key(&container.id) {
                return Err(LootError::DuplicateContainer(container.id));
            }
            rules.containers.insert(container.id.clone(), container);
        }
        rules.validate()?;
        Ok(rules)
    }

    /// Checks all tables and container-to-table references.
    ///
    /// # Errors
    ///
    /// Returns an error when a table is invalid or a container references a
    /// table that is not present.
    pub fn validate(&self) -> Result<(), LootError> {
        for table in self.tables.values() {
            table.validate()?;
        }
        for container in self.containers.values() {
            if !self.tables.contains_key(&container.table) {
                return Err(LootError::MissingTable {
                    container: container.id.clone(),
                    table: container.table.clone(),
                });
            }
        }
        Ok(())
    }

    /// Returns a loot table by identifier.
    #[must_use]
    pub fn table(&self, id: &ContentId) -> Option<&LootTable> {
        self.tables.get(id)
    }

    /// Returns a loot source by identifier.
    #[must_use]
    pub fn container(&self, id: &ContentId) -> Option<&LootContainer> {
        self.containers.get(id)
    }

    /// Iterates over campaign loot tables in stable identifier order.
    pub fn tables(&self) -> impl Iterator<Item = &LootTable> {
        self.tables.values()
    }

    /// Iterates over campaign loot containers in stable identifier order.
    pub fn containers(&self) -> impl Iterator<Item = &LootContainer> {
        self.containers.values()
    }
}

/// Selects and simulates a one-time loot claim without mutating game state.
pub(crate) fn handle_loot_claim(
    state: &GameState,
    inventory_rules: &InventoryRules,
    loot_rules: &LootRules,
    rng: &mut ChaCha8Rng,
    container_id: &ContentId,
) -> ItemEvent {
    let result = (|| {
        let container = loot_rules
            .container(container_id)
            .ok_or_else(|| LootError::UnknownContainer(container_id.clone()))?;
        if container.scene != state.active_scene {
            return Err(LootError::ContainerNotActive(container.id.clone()));
        }
        if state.claimed_loot_containers.contains(&container.id) {
            return Err(LootError::AlreadyClaimed(container.id.clone()));
        }
        let table = loot_rules
            .table(&container.table)
            .ok_or_else(|| LootError::MissingTable {
                container: container.id.clone(),
                table: container.table.clone(),
            })?;
        let mut next_rng = rng.clone();
        let selection = table.select(&mut next_rng)?;
        let entry = table
            .entry(&selection.entry)
            .ok_or(LootError::InvalidSelection)?;
        let mut current_inventory = state.inventory.clone();
        let mut current_balance = state.money;
        let created_instances = grant_rewards(
            entry,
            &mut current_inventory,
            &mut current_balance,
            inventory_rules,
        )?;
        *rng = next_rng;
        Ok(ItemEvent::LootClaimed {
            container: container.id.clone(),
            selection,
            entry: Box::new(entry.clone()),
            created_instances,
            previous_inventory: Box::new(state.inventory.clone()),
            current_inventory: Box::new(current_inventory),
            previous_balance: state.money,
            current_balance,
        })
    })();

    result.unwrap_or_else(|error| ItemEvent::ItemCommandRejected {
        reason: error.to_string(),
    })
}

/// Revalidates a loot claim and atomically applies its selected rewards.
pub(crate) fn apply_loot_claim_event(
    state: &mut GameState,
    inventory_rules: &InventoryRules,
    loot_rules: &LootRules,
    event: &ItemEvent,
) {
    let ItemEvent::LootClaimed {
        container: container_id,
        selection,
        entry: recorded_entry,
        created_instances: recorded_instances,
        previous_inventory,
        current_inventory,
        previous_balance,
        current_balance,
    } = event
    else {
        return;
    };

    let Some(container) = loot_rules.container(container_id) else {
        return;
    };
    if container.scene != state.active_scene
        || state.claimed_loot_containers.contains(container_id)
        || state.inventory != **previous_inventory
        || state.money != *previous_balance
    {
        return;
    }
    let Some(table) = loot_rules.table(&container.table) else {
        return;
    };
    let mut replay_rng = ChaCha8Rng::seed_from_u64(state.rng_seed);
    for _ in 0..state.rng_counter {
        let _ = replay_rng.next_u32();
    }
    let Ok(replayed_selection) = table.select(&mut replay_rng) else {
        return;
    };
    if replayed_selection != *selection {
        return;
    }
    let Some(expected_entry) = table.entry(&selection.entry) else {
        return;
    };
    if expected_entry != recorded_entry.as_ref() {
        return;
    }

    let mut next_inventory = state.inventory.clone();
    let mut next_balance = state.money;
    let Ok(created_instances) = grant_rewards(
        expected_entry,
        &mut next_inventory,
        &mut next_balance,
        inventory_rules,
    ) else {
        return;
    };
    let Some(next_rng_counter) = state
        .rng_counter
        .checked_add(selection.random_values_consumed)
    else {
        return;
    };
    if created_instances != *recorded_instances
        || next_inventory != **current_inventory
        || next_balance != *current_balance
    {
        return;
    }

    state.inventory = next_inventory;
    state.money = next_balance;
    state.claimed_loot_containers.insert(container_id.clone());
    state.rng_counter = next_rng_counter;
}

fn grant_rewards(
    entry: &LootEntry,
    inventory: &mut Inventory,
    balance: &mut Money,
    inventory_rules: &InventoryRules,
) -> Result<Vec<ItemInstanceId>, LootError> {
    let mut created_instances = Vec::new();
    for reward in &entry.rewards {
        match reward {
            LootReward::Stack {
                item,
                quantity,
                required_quest_reward,
            } => {
                let item_rules = inventory_rules
                    .get(item)
                    .ok_or_else(|| LootError::MissingItemRules(item.clone()))?;
                if item_rules.stack_limit.is_none() {
                    return Err(LootError::StackRewardForUniqueItem(item.clone()));
                }
                if *required_quest_reward {
                    inventory.add_required_quest_stack(item.clone(), *quantity, inventory_rules)?;
                } else {
                    inventory.add_stack(item.clone(), *quantity, inventory_rules)?;
                }
            }
            LootReward::Unique {
                item,
                quantity,
                charges,
                quality,
                required_quest_reward,
            } => {
                let item_rules = inventory_rules
                    .get(item)
                    .ok_or_else(|| LootError::MissingItemRules(item.clone()))?;
                if item_rules.stack_limit.is_some() {
                    return Err(LootError::UniqueRewardForStackItem(item.clone()));
                }
                for _ in 0..*quantity {
                    let instance = if *required_quest_reward {
                        inventory.add_required_quest_unique_item(
                            item.clone(),
                            *charges,
                            *quality,
                            None,
                            inventory_rules,
                        )?
                    } else {
                        inventory.add_unique_item(
                            item.clone(),
                            *charges,
                            *quality,
                            None,
                            inventory_rules,
                        )?
                    };
                    created_instances.push(instance);
                }
            }
            LootReward::Currency { amount } => {
                *balance = balance.checked_add(*amount)?;
            }
        }
    }
    Ok(created_instances)
}

/// The selected table entry and random-stream cost for one loot roll.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LootSelection {
    /// Loot table used for the roll.
    pub table: ContentId,
    /// Selected entry identifier.
    pub entry: ContentId,
    /// Number of 32-bit random values consumed by selection.
    pub random_values_consumed: u64,
}

/// Invalid loot table data or selection state.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum LootError {
    /// A loot table has no entries.
    #[error("loot table `{0}` has no entries")]
    EmptyTable(ContentId),
    /// A loot entry has no chance to be selected.
    #[error("loot entry `{0}` must have a positive weight")]
    ZeroWeight(ContentId),
    /// Entry identifiers must be unique within a table.
    #[error("loot table contains duplicate entry `{0}`")]
    DuplicateEntry(ContentId),
    /// A table entry has no reward to grant.
    #[error("loot entry `{0}` has no rewards")]
    EmptyReward(ContentId),
    /// An item reward has an invalid zero quantity.
    #[error("loot entry `{entry}` grants zero copies of `{item}`")]
    ZeroRewardQuantity {
        /// Entry whose reward quantity is invalid.
        entry: ContentId,
        /// Item with a zero reward quantity.
        item: ContentId,
    },
    /// A currency reward must be greater than zero.
    #[error("loot entry `{0}` grants zero currency")]
    ZeroCurrencyReward(ContentId),
    /// Entry weights cannot be added within the supported range.
    #[error("total weight for loot table `{0}` overflows")]
    WeightOverflow(ContentId),
    /// Selection's random stream counter cannot be incremented.
    #[error("loot selection random counter overflows")]
    RandomCounterOverflow,
    /// The checked selection value did not map to an entry.
    #[error("loot selection did not resolve to a table entry")]
    InvalidSelection,
    /// A loot table identifier is repeated.
    #[error("loot table `{0}` is declared more than once")]
    DuplicateTable(ContentId),
    /// A loot container identifier is repeated.
    #[error("loot container `{0}` is declared more than once")]
    DuplicateContainer(ContentId),
    /// A loot container references a missing table.
    #[error("loot container `{container}` references missing table `{table}`")]
    MissingTable {
        /// Container with the invalid table reference.
        container: ContentId,
        /// Table that could not be found.
        table: ContentId,
    },
    /// A requested loot source is not part of the active campaign.
    #[error("loot container `{0}` does not exist")]
    UnknownContainer(ContentId),
    /// The loot source belongs to a different scene.
    #[error("loot container `{0}` is not available in the active scene")]
    ContainerNotActive(ContentId),
    /// A one-time loot source was already collected.
    #[error("loot container `{0}` has already been collected")]
    AlreadyClaimed(ContentId),
    /// A reward item is not configured for inventory use.
    #[error("loot reward item `{0}` has no inventory rules")]
    MissingItemRules(ContentId),
    /// A stack reward refers to an item configured for unique instances.
    #[error("loot stack reward `{0}` is configured as a unique item")]
    StackRewardForUniqueItem(ContentId),
    /// A unique reward refers to an item configured for stacking.
    #[error("loot unique reward `{0}` is configured as stackable")]
    UniqueRewardForStackItem(ContentId),
    /// The inventory could not accept a reward.
    #[error(transparent)]
    Inventory(#[from] InventoryError),
    /// Currency could not be updated for a reward.
    #[error(transparent)]
    Economy(#[from] EconomyError),
}

#[cfg(test)]
mod tests {
    use rand::{RngCore, SeedableRng};
    use rand_chacha::ChaCha8Rng;

    use super::{LootEntry, LootError, LootReward, LootTable};
    use crate::{ContentId, Money};

    fn id(value: &str) -> ContentId {
        ContentId::new(value).expect("test IDs are valid")
    }

    fn reward() -> Vec<LootReward> {
        vec![LootReward::Currency {
            amount: Money::new(1).unwrap(),
        }]
    }

    fn table() -> LootTable {
        LootTable::new(
            id("academy.loot.classroom-cache"),
            vec![
                LootEntry {
                    id: id("academy.loot-entry.common-ink"),
                    weight: 3,
                    rewards: reward(),
                },
                LootEntry {
                    id: id("academy.loot-entry.rare-treat"),
                    weight: 1,
                    rewards: reward(),
                },
            ],
        )
        .expect("test loot table is valid")
    }

    #[test]
    fn weighted_loot_selection_is_reproducible_and_records_rng_consumption() {
        let loot = table();
        let mut first_rng = ChaCha8Rng::seed_from_u64(42);
        let mut resumed_rng = ChaCha8Rng::seed_from_u64(42);
        let mut expected_rng = ChaCha8Rng::seed_from_u64(42);

        let first = loot.select(&mut first_rng).unwrap();
        let resumed = loot.select(&mut resumed_rng).unwrap();
        let _ = expected_rng.next_u32();
        let _ = expected_rng.next_u32();

        assert_eq!(first, resumed);
        assert_eq!(first_rng.next_u32(), expected_rng.next_u32());
        assert_eq!(first.table, id("academy.loot.classroom-cache"));
        assert!(matches!(
            first.entry.as_str(),
            "academy.loot-entry.common-ink" | "academy.loot-entry.rare-treat"
        ));
        assert_eq!(first.random_values_consumed, 2);
    }

    #[test]
    fn loot_table_validation_rejects_empty_zero_weight_and_duplicate_entries() {
        assert_eq!(
            LootTable::new(id("academy.loot.empty"), Vec::new()),
            Err(LootError::EmptyTable(id("academy.loot.empty")))
        );
        assert_eq!(
            LootTable::new(
                id("academy.loot.zero-weight"),
                vec![LootEntry {
                    id: id("academy.loot-entry.zero"),
                    weight: 0,
                    rewards: reward(),
                }],
            ),
            Err(LootError::ZeroWeight(id("academy.loot-entry.zero")))
        );
        assert_eq!(
            LootTable::new(
                id("academy.loot.duplicate"),
                vec![
                    LootEntry {
                        id: id("academy.loot-entry.duplicate"),
                        weight: 1,
                        rewards: reward(),
                    },
                    LootEntry {
                        id: id("academy.loot-entry.duplicate"),
                        weight: 2,
                        rewards: reward(),
                    },
                ],
            ),
            Err(LootError::DuplicateEntry(id(
                "academy.loot-entry.duplicate"
            )))
        );
    }

    #[test]
    fn loot_table_validation_rejects_weight_overflow() {
        assert_eq!(
            LootTable::new(
                id("academy.loot.overflow"),
                vec![
                    LootEntry {
                        id: id("academy.loot-entry.large"),
                        weight: u64::MAX,
                        rewards: reward(),
                    },
                    LootEntry {
                        id: id("academy.loot-entry.one"),
                        weight: 1,
                        rewards: reward(),
                    },
                ],
            ),
            Err(LootError::WeightOverflow(id("academy.loot.overflow")))
        );
    }
}
