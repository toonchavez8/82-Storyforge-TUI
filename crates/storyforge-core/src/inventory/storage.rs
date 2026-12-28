//! Stack and unique-item storage with deterministic capacity checks.

use super::{
    BTreeMap, BTreeSet, ContentId, Inventory, InventoryError, InventoryRules, ItemInstance,
    ItemInstanceId, ItemQuality, add_capacity, required_item_rules,
};

impl Inventory {
    /// Creates an empty inventory with the supplied capacity.
    #[must_use]
    pub const fn new(capacity_slots: u16) -> Self {
        Self {
            stacks: BTreeMap::new(),
            unique_items: BTreeMap::new(),
            quest_items: BTreeSet::new(),
            capacity_slots,
            next_instance_id: 1,
        }
    }

    /// Returns stack quantities keyed by content ID.
    #[must_use]
    pub const fn stacks(&self) -> &BTreeMap<ContentId, u32> {
        &self.stacks
    }

    /// Returns uniquely tracked items keyed by deterministic instance ID.
    #[must_use]
    pub const fn unique_items(&self) -> &BTreeMap<ItemInstanceId, ItemInstance> {
        &self.unique_items
    }

    /// Returns protected quest-item definitions currently carried.
    #[must_use]
    pub const fn quest_items(&self) -> &BTreeSet<ContentId> {
        &self.quest_items
    }

    /// Returns the maximum number of capacity units this inventory holds.
    #[must_use]
    pub const fn capacity_slots(&self) -> u16 {
        self.capacity_slots
    }

    /// Raises capacity to a minimum from an upgraded campaign without
    /// changing held items, their IDs, or a larger existing capacity.
    pub fn ensure_capacity(&mut self, minimum_slots: u16) {
        self.capacity_slots = self.capacity_slots.max(minimum_slots);
    }

    /// Returns the deterministic ID that will be assigned to the next unique item.
    #[must_use]
    pub const fn next_instance_id(&self) -> u64 {
        self.next_instance_id
    }

    /// Calculates occupied capacity from the current content rules.
    ///
    /// # Errors
    ///
    /// Returns an error if owned content has no inventory rules or if the
    /// computed capacity overflows.
    pub fn used_slots(&self, rules: &InventoryRules) -> Result<u64, InventoryError> {
        let mut used = 0_u64;
        for (item, quantity) in &self.stacks {
            let item_rules = required_item_rules(rules, item)?;
            if item_rules.stack_limit.is_none() {
                return Err(InventoryError::NotStackable(item.clone()));
            }
            used = add_capacity(used, *quantity, item_rules.slot_cost)?;
        }
        for instance in self.unique_items.values() {
            let item_rules = required_item_rules(rules, &instance.definition_id)?;
            if item_rules.stack_limit.is_some() {
                return Err(InventoryError::NotUnique(instance.definition_id.clone()));
            }
            used = add_capacity(used, 1, item_rules.slot_cost)?;
        }
        Ok(used)
    }

    /// Calculates carried weight in half pounds when the ruleset supplies weights.
    ///
    /// # Errors
    ///
    /// Returns an error for missing weights or arithmetic overflow.
    pub fn weight_half_pounds(
        &self,
        rules: &InventoryRules,
    ) -> Result<Option<u64>, InventoryError> {
        if rules.weights_half_pounds.is_empty() {
            return Ok(None);
        }
        let mut total = 0_u64;
        for (item, quantity) in &self.stacks {
            let weight = u64::from(rules.item_weight(item)?)
                .checked_mul(u64::from(*quantity))
                .ok_or(InventoryError::CapacityOverflow)?;
            total = total
                .checked_add(weight)
                .ok_or(InventoryError::CapacityOverflow)?;
        }
        for instance in self.unique_items.values() {
            total = total
                .checked_add(u64::from(rules.item_weight(&instance.definition_id)?))
                .ok_or(InventoryError::CapacityOverflow)?;
        }
        Ok(Some(total))
    }

    fn check_added_weight(
        &self,
        item: &ContentId,
        quantity: u32,
        rules: &InventoryRules,
    ) -> Result<(), InventoryError> {
        let Some(limit) = rules.carrying_limit_half_pounds else {
            return Ok(());
        };
        let added = u64::from(rules.item_weight(item)?)
            .checked_mul(u64::from(quantity))
            .ok_or(InventoryError::CapacityOverflow)?;
        if added == 0 {
            return Ok(());
        }
        let required = self
            .weight_half_pounds(rules)?
            .unwrap_or_default()
            .checked_add(added)
            .ok_or(InventoryError::CapacityOverflow)?;
        if required > u64::from(limit) {
            return Err(InventoryError::WeightExceeded { limit, required });
        }
        Ok(())
    }

    /// Adds copies to an existing or new stack after validating limits and space.
    ///
    /// # Errors
    ///
    /// Returns an error for a zero quantity, missing or invalid item rules,
    /// unique-only items, a stack-limit violation, or insufficient capacity.
    pub fn add_stack(
        &mut self,
        item: ContentId,
        quantity: u32,
        rules: &InventoryRules,
    ) -> Result<(), InventoryError> {
        if quantity == 0 {
            return Err(InventoryError::InvalidQuantity);
        }
        let item_rules = required_item_rules(rules, &item)?;
        let stack_limit = item_rules
            .stack_limit
            .ok_or_else(|| InventoryError::NotStackable(item.clone()))?;
        let current = self.stacks.get(&item).copied().unwrap_or_default();
        let updated =
            current
                .checked_add(quantity)
                .ok_or_else(|| InventoryError::StackLimitExceeded {
                    item: item.clone(),
                    limit: stack_limit,
                    requested: u32::MAX,
                })?;
        if updated > stack_limit {
            return Err(InventoryError::StackLimitExceeded {
                item: item.clone(),
                limit: stack_limit,
                requested: updated,
            });
        }
        let used = self.used_slots(rules)?;
        let required = add_capacity(used, quantity, item_rules.slot_cost)?;
        self.check_capacity(required)?;
        self.check_added_weight(&item, quantity, rules)?;

        self.stacks.insert(item.clone(), updated);
        if item_rules.quest_item {
            self.quest_items.insert(item);
        }
        Ok(())
    }

    /// Adds a stack awarded as a required quest reward without applying
    /// capacity limits and protects it from generic removal or sale.
    ///
    /// Stackability and the pack-defined per-stack limit still apply.
    ///
    /// # Errors
    ///
    /// Returns an error for a zero quantity, missing or invalid item rules,
    /// unique-only items, or a stack-limit violation.
    pub fn add_required_quest_stack(
        &mut self,
        item: ContentId,
        quantity: u32,
        rules: &InventoryRules,
    ) -> Result<(), InventoryError> {
        if quantity == 0 {
            return Err(InventoryError::InvalidQuantity);
        }
        let item_rules = required_item_rules(rules, &item)?;
        let stack_limit = item_rules
            .stack_limit
            .ok_or_else(|| InventoryError::NotStackable(item.clone()))?;
        let current = self.stacks.get(&item).copied().unwrap_or_default();
        let updated =
            current
                .checked_add(quantity)
                .ok_or_else(|| InventoryError::StackLimitExceeded {
                    item: item.clone(),
                    limit: stack_limit,
                    requested: u32::MAX,
                })?;
        if updated > stack_limit {
            return Err(InventoryError::StackLimitExceeded {
                item: item.clone(),
                limit: stack_limit,
                requested: updated,
            });
        }
        self.stacks.insert(item.clone(), updated);
        self.quest_items.insert(item);
        Ok(())
    }

    /// Removes copies from a stack unless its content is a protected quest item.
    ///
    /// # Errors
    ///
    /// Returns an error for a zero quantity, missing or invalid rules, a
    /// unique-only item, a protected quest item, or insufficient quantity.
    pub fn remove_stack(
        &mut self,
        item: &ContentId,
        quantity: u32,
        rules: &InventoryRules,
    ) -> Result<(), InventoryError> {
        if quantity == 0 {
            return Err(InventoryError::InvalidQuantity);
        }
        let item_rules = required_item_rules(rules, item)?;
        if item_rules.stack_limit.is_none() {
            return Err(InventoryError::NotStackable(item.clone()));
        }
        if self.quest_items.contains(item) || item_rules.quest_item {
            return Err(InventoryError::QuestItemProtected(item.clone()));
        }
        let current =
            self.stacks
                .get(item)
                .copied()
                .ok_or_else(|| InventoryError::InsufficientQuantity {
                    item: item.clone(),
                    requested: quantity,
                    available: 0,
                })?;
        if quantity > current {
            return Err(InventoryError::InsufficientQuantity {
                item: item.clone(),
                requested: quantity,
                available: current,
            });
        }
        if quantity == current {
            self.stacks.remove(item);
            self.quest_items.remove(item);
        } else {
            self.stacks.insert(item.clone(), current - quantity);
        }
        Ok(())
    }

    /// Applies a previously validated stack quantity change when its expected
    /// prior count still matches the current inventory.
    pub(crate) fn apply_stack_quantity_from_event(
        &mut self,
        item: &ContentId,
        previous_quantity: u32,
        current_quantity: u32,
        quest_item: bool,
        rules: &InventoryRules,
    ) -> bool {
        let stored_quantity = self.stacks.get(item).copied().unwrap_or_default();
        if stored_quantity != previous_quantity || previous_quantity == current_quantity {
            return false;
        }
        if current_quantity < previous_quantity && (quest_item || self.quest_items.contains(item)) {
            return false;
        }
        if current_quantity > previous_quantity
            && self
                .check_added_weight(item, current_quantity - previous_quantity, rules)
                .is_err()
        {
            return false;
        }

        if current_quantity == 0 {
            self.stacks.remove(item);
            self.quest_items.remove(item);
        } else {
            self.stacks.insert(item.clone(), current_quantity);
            if quest_item {
                self.quest_items.insert(item.clone());
            }
        }
        true
    }

    /// Applies an item-creation event only when its instance counter is current.
    pub(crate) fn apply_unique_item_from_event(
        &mut self,
        instance: &ItemInstance,
        previous_next_instance_id: u64,
        current_next_instance_id: u64,
        quest_item: bool,
        rules: &InventoryRules,
    ) -> bool {
        let Some(expected_next_instance_id) = previous_next_instance_id.checked_add(1) else {
            return false;
        };
        if self.next_instance_id != previous_next_instance_id
            || instance.instance_id != ItemInstanceId(previous_next_instance_id)
            || current_next_instance_id != expected_next_instance_id
        {
            return false;
        }

        let mut candidate = self.clone();
        let Ok(created_id) = candidate.add_unique_item(
            instance.definition_id.clone(),
            instance.charges,
            instance.quality,
            instance.custom_name.clone(),
            rules,
        ) else {
            return false;
        };
        if created_id != instance.instance_id
            || candidate.next_instance_id != current_next_instance_id
            || candidate.unique_items.get(&created_id) != Some(instance)
            || rules
                .get(&instance.definition_id)
                .is_none_or(|profile| profile.quest_item != quest_item)
        {
            return false;
        }
        *self = candidate;
        true
    }

    /// Applies a removal event when the exact owned instance is still present.
    pub(crate) fn apply_unique_item_removal_from_event(
        &mut self,
        instance: &ItemInstance,
        rules: &InventoryRules,
    ) -> bool {
        if self.unique_items.get(&instance.instance_id) != Some(instance) {
            return false;
        }
        let mut candidate = self.clone();
        let Ok(removed) = candidate.remove_unique_item(instance.instance_id, rules) else {
            return false;
        };
        if removed != *instance {
            return false;
        }
        *self = candidate;
        true
    }

    /// Creates a uniquely tracked item using this inventory's deterministic ID counter.
    ///
    /// # Errors
    ///
    /// Returns an error for missing or invalid item rules, a stackable item,
    /// insufficient capacity, or an exhausted instance-ID counter.
    pub fn add_unique_item(
        &mut self,
        definition_id: ContentId,
        charges: Option<u16>,
        quality: ItemQuality,
        custom_name: Option<String>,
        rules: &InventoryRules,
    ) -> Result<ItemInstanceId, InventoryError> {
        let item_rules = required_item_rules(rules, &definition_id)?;
        if item_rules.stack_limit.is_some() {
            return Err(InventoryError::NotUnique(definition_id));
        }
        let used = self.used_slots(rules)?;
        let required = add_capacity(used, 1, item_rules.slot_cost)?;
        self.check_capacity(required)?;
        self.check_added_weight(&definition_id, 1, rules)?;
        let next_id = self
            .next_instance_id
            .checked_add(1)
            .ok_or(InventoryError::InstanceIdExhausted)?;
        let instance_id = ItemInstanceId(self.next_instance_id);
        let instance = ItemInstance {
            instance_id,
            definition_id: definition_id.clone(),
            charges,
            quality,
            custom_name,
        };

        self.unique_items.insert(instance_id, instance);
        if item_rules.quest_item {
            self.quest_items.insert(definition_id);
        }
        self.next_instance_id = next_id;
        Ok(instance_id)
    }

    /// Creates a protected unique item as a required quest reward without
    /// applying inventory capacity limits.
    ///
    /// # Errors
    ///
    /// Returns an error for missing or invalid item rules, a stackable item,
    /// or an exhausted deterministic instance-ID counter.
    pub fn add_required_quest_unique_item(
        &mut self,
        definition_id: ContentId,
        charges: Option<u16>,
        quality: ItemQuality,
        custom_name: Option<String>,
        rules: &InventoryRules,
    ) -> Result<ItemInstanceId, InventoryError> {
        let item_rules = required_item_rules(rules, &definition_id)?;
        if item_rules.stack_limit.is_some() {
            return Err(InventoryError::NotUnique(definition_id));
        }
        let next_id = self
            .next_instance_id
            .checked_add(1)
            .ok_or(InventoryError::InstanceIdExhausted)?;
        let instance_id = ItemInstanceId(self.next_instance_id);
        self.unique_items.insert(
            instance_id,
            ItemInstance {
                instance_id,
                definition_id: definition_id.clone(),
                charges,
                quality,
                custom_name,
            },
        );
        self.quest_items.insert(definition_id);
        self.next_instance_id = next_id;
        Ok(instance_id)
    }

    /// Removes an owned unique instance unless it is a protected quest item.
    ///
    /// The caller must unequip the instance before removing it from inventory.
    ///
    /// # Errors
    ///
    /// Returns an error when the item does not exist, its rules are missing or
    /// invalid, or its definition is protected as a quest item.
    pub fn remove_unique_item(
        &mut self,
        instance_id: ItemInstanceId,
        rules: &InventoryRules,
    ) -> Result<ItemInstance, InventoryError> {
        let instance = self
            .unique_items
            .get(&instance_id)
            .ok_or(InventoryError::InstanceNotFound(instance_id))?;
        let item_rules = required_item_rules(rules, &instance.definition_id)?;
        if item_rules.stack_limit.is_some() {
            return Err(InventoryError::NotUnique(instance.definition_id.clone()));
        }
        if self.quest_items.contains(&instance.definition_id) || item_rules.quest_item {
            return Err(InventoryError::QuestItemProtected(
                instance.definition_id.clone(),
            ));
        }
        self.unique_items
            .remove(&instance_id)
            .ok_or(InventoryError::InstanceNotFound(instance_id))
    }

    /// Restores a previously removed unique instance without changing its ID.
    ///
    /// This is used when a saved duel returns an exact item instance to its
    /// owner. The normal capacity and weight checks still apply.
    pub(crate) fn restore_unique_item(
        &mut self,
        instance: ItemInstance,
        rules: &InventoryRules,
    ) -> Result<(), InventoryError> {
        let item_rules = required_item_rules(rules, &instance.definition_id)?;
        if item_rules.stack_limit.is_some() {
            return Err(InventoryError::NotUnique(instance.definition_id));
        }
        if self.unique_items.contains_key(&instance.instance_id) {
            return Err(InventoryError::InstanceAlreadyOwned(instance.instance_id));
        }
        let used = self.used_slots(rules)?;
        let required = add_capacity(used, 1, item_rules.slot_cost)?;
        self.check_capacity(required)?;
        self.check_added_weight(&instance.definition_id, 1, rules)?;
        let next_id = instance
            .instance_id
            .0
            .checked_add(1)
            .ok_or(InventoryError::InstanceIdExhausted)?;
        self.next_instance_id = self.next_instance_id.max(next_id);
        if item_rules.quest_item {
            self.quest_items.insert(instance.definition_id.clone());
        }
        self.unique_items.insert(instance.instance_id, instance);
        Ok(())
    }

    // Keep the same instance identity while a charged consumable has doses left.
    pub(crate) fn spend_unique_charge(
        &mut self,
        instance_id: ItemInstanceId,
        rules: &InventoryRules,
    ) -> Result<(ItemInstance, u16), InventoryError> {
        let remaining = self
            .unique_items
            .get(&instance_id)
            .ok_or(InventoryError::InstanceNotFound(instance_id))?
            .charges
            .and_then(|charges| charges.checked_sub(1))
            .ok_or(InventoryError::InvalidQuantity)?;
        let original = self.remove_unique_item(instance_id, rules)?;
        if remaining > 0 {
            let mut updated = original.clone();
            updated.charges = Some(remaining);
            self.unique_items.insert(instance_id, updated);
        }
        Ok((original, remaining))
    }

    fn check_capacity(&self, required: u64) -> Result<(), InventoryError> {
        if required > u64::from(self.capacity_slots) {
            Err(InventoryError::CapacityExceeded {
                capacity: self.capacity_slots,
                required,
            })
        } else {
            Ok(())
        }
    }
}
