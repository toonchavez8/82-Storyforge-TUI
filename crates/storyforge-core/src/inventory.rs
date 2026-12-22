use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use crate::{CharacterAggregate, ContentId, RulePredicate};

/// Stable identifier for one uniquely tracked item instance.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct ItemInstanceId(pub u64);

/// Quality recorded on one unique item instance.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum ItemQuality {
    /// A damaged or otherwise flawed result.
    Flawed,
    /// An ordinary item.
    Standard,
    /// An exceptional item.
    Exceptional,
}

/// One non-stackable item owned by a character.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ItemInstance {
    /// Deterministic identity assigned when the item enters inventory.
    pub instance_id: ItemInstanceId,
    /// Content definition that supplies this item's rules.
    pub definition_id: ContentId,
    /// Remaining charges for a charged item.
    pub charges: Option<u16>,
    /// Quality of this specific instance.
    pub quality: ItemQuality,
    /// Optional player-authored display name.
    pub custom_name: Option<String>,
}

/// A ruleset item slot used by the generic equipment model.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum EquipmentSlot {
    /// A character's wand.
    Wand,
    /// A character's robe or armor.
    Robe,
    /// The first accessory slot.
    AccessoryOne,
    /// The second accessory slot.
    AccessoryTwo,
    /// A utility item slot.
    Utility,
    /// Gear worn or carried by a familiar.
    FamiliarGear,
    /// A weapon held by the character.
    Weapon,
    /// A second light melee weapon, selected through the offhand action.
    OffhandWeapon,
    /// A shield held in the other hand.
    Shield,
}

/// Inventory limits and equipment slot supplied by validated content.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct InventoryItemRules {
    /// Capacity units consumed by each copy of this item.
    pub slot_cost: u16,
    /// Maximum quantity in one stack, or `None` for unique instances.
    pub stack_limit: Option<u32>,
    /// Whether generic sell, drop, and consume commands must protect this item.
    pub quest_item: bool,
    /// Equipment slot for a unique item that can be equipped.
    pub equipment_slot: Option<EquipmentSlot>,
    /// Character requirements checked before equipping this item.
    #[serde(default)]
    pub equipment_requirements: Vec<RulePredicate>,
    /// Whether this unique item must be attuned before it can be equipped.
    #[serde(default)]
    pub requires_attunement: bool,
    /// Character requirements checked before this item can be attuned.
    #[serde(default)]
    pub attunement_requirements: Vec<RulePredicate>,
    /// Item tags that cannot be present on another simultaneously equipped item.
    #[serde(default)]
    pub incompatible_equipment_tags: BTreeSet<ContentId>,
}

/// Content rules required to validate inventory capacity and stacking.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct InventoryRules {
    items: BTreeMap<ContentId, InventoryItemRules>,
    #[serde(default)]
    item_tags: BTreeMap<ContentId, BTreeSet<ContentId>>,
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    offhand_eligible: BTreeSet<ContentId>,
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    two_handed: BTreeSet<ContentId>,
    #[serde(default)]
    attunement_limit: Option<u8>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    weights_half_pounds: BTreeMap<ContentId, u32>,
    #[serde(skip)]
    carrying_limit_half_pounds: Option<u32>,
}

impl InventoryRules {
    /// Creates an empty item-rules table.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            items: BTreeMap::new(),
            item_tags: BTreeMap::new(),
            offhand_eligible: BTreeSet::new(),
            two_handed: BTreeSet::new(),
            attunement_limit: None,
            weights_half_pounds: BTreeMap::new(),
            carrying_limit_half_pounds: None,
        }
    }

    /// Creates rules with the attunement capacity declared by the active pack.
    ///
    /// # Errors
    ///
    /// Returns [`InventoryError::InvalidAttunementLimit`] when a declared
    /// capacity is zero.
    pub fn with_attunement_limit(limit: Option<u8>) -> Result<Self, InventoryError> {
        if limit == Some(0) {
            return Err(InventoryError::InvalidAttunementLimit);
        }
        Ok(Self {
            items: BTreeMap::new(),
            item_tags: BTreeMap::new(),
            offhand_eligible: BTreeSet::new(),
            two_handed: BTreeSet::new(),
            attunement_limit: limit,
            weights_half_pounds: BTreeMap::new(),
            carrying_limit_half_pounds: None,
        })
    }

    /// Adds or replaces a content definition's inventory rules.
    ///
    /// # Errors
    ///
    /// Returns [`InventoryError::InvalidSlotCost`] or
    /// [`InventoryError::InvalidStackLimit`] when the rule cannot describe a
    /// usable inventory item.
    pub fn insert(
        &mut self,
        item: ContentId,
        rules: InventoryItemRules,
    ) -> Result<Option<InventoryItemRules>, InventoryError> {
        validate_item_rules(&item, &rules)?;
        if rules.requires_attunement && self.attunement_limit.is_none() {
            return Err(InventoryError::AttunementUnavailable);
        }
        if !rules.requires_attunement && !rules.attunement_requirements.is_empty() {
            return Err(InventoryError::UnexpectedAttunementRequirements(item));
        }
        Ok(self.items.insert(item, rules))
    }

    /// Looks up the inventory rules for one content item.
    #[must_use]
    pub fn get(&self, item: &ContentId) -> Option<&InventoryItemRules> {
        self.items.get(item)
    }

    /// Associates content tags with one item that has inventory rules.
    ///
    /// Tags are used by pack-authored equipment compatibility rules.
    ///
    /// # Errors
    ///
    /// Returns [`InventoryError::MissingItemRules`] when the item has no
    /// inventory profile in this rules table.
    pub fn set_item_tags(
        &mut self,
        item: ContentId,
        tags: BTreeSet<ContentId>,
    ) -> Result<(), InventoryError> {
        if !self.items.contains_key(&item) {
            return Err(InventoryError::MissingItemRules(item));
        }
        self.item_tags.insert(item, tags);
        Ok(())
    }

    /// Returns the content tags attached to one inventory item.
    #[must_use]
    pub fn item_tags(&self, item: &ContentId) -> Option<&BTreeSet<ContentId>> {
        self.item_tags.get(item)
    }

    /// Marks a unique weapon as eligible for the second weapon slot.
    ///
    /// # Errors
    ///
    /// Returns an error when the item lacks a unique Weapon-slot profile.
    pub fn set_offhand_eligible(&mut self, item: ContentId) -> Result<(), InventoryError> {
        let profile = self
            .get(&item)
            .ok_or_else(|| InventoryError::MissingItemRules(item.clone()))?;
        if profile.stack_limit.is_some() || profile.equipment_slot != Some(EquipmentSlot::Weapon) {
            return Err(InventoryError::InvalidOffhandWeapon);
        }
        self.offhand_eligible.insert(item);
        Ok(())
    }

    /// Returns whether a content item is a light melee weapon.
    #[must_use]
    pub fn is_offhand_eligible(&self, item: &ContentId) -> bool {
        self.offhand_eligible.contains(item)
    }

    /// Marks a unique weapon as requiring both hands.
    ///
    /// # Errors
    /// Returns an error when the item has no unique Weapon-slot profile.
    pub fn set_two_handed(&mut self, item: ContentId) -> Result<(), InventoryError> {
        let profile = self
            .get(&item)
            .ok_or_else(|| InventoryError::MissingItemRules(item.clone()))?;
        if profile.stack_limit.is_some() || profile.equipment_slot != Some(EquipmentSlot::Weapon) {
            return Err(InventoryError::InvalidTwoHandedWeapon);
        }
        self.two_handed.insert(item);
        Ok(())
    }

    /// Returns whether a weapon requires both hands.
    #[must_use]
    pub fn is_two_handed(&self, item: &ContentId) -> bool {
        self.two_handed.contains(item)
    }

    /// Returns the pack-defined maximum number of attuned item instances.
    #[must_use]
    pub const fn attunement_limit(&self) -> Option<u8> {
        self.attunement_limit
    }

    /// Configures item weights in half pounds. An empty map disables weight tracking.
    ///
    /// # Errors
    ///
    /// Returns an error if a weighted item has no inventory profile or an
    /// inventory profile has no weight.
    pub fn set_item_weights(
        &mut self,
        weights: BTreeMap<ContentId, u32>,
    ) -> Result<(), InventoryError> {
        if !weights.is_empty() {
            if let Some(item) = weights.keys().find(|item| !self.items.contains_key(*item)) {
                return Err(InventoryError::MissingItemRules(item.clone()));
            }
            if let Some(item) = self.items.keys().find(|item| !weights.contains_key(*item)) {
                return Err(InventoryError::MissingItemWeight(item.clone()));
            }
        }
        self.weights_half_pounds = weights;
        Ok(())
    }

    pub(crate) fn set_carrying_weights(
        &mut self,
        weights: &BTreeMap<ContentId, u32>,
        limit: Option<u32>,
    ) {
        self.weights_half_pounds.clone_from(weights);
        self.carrying_limit_half_pounds = limit;
    }

    // Companion inventories use authored slots until companions have ability scores.
    pub(crate) fn for_companion(&self) -> Self {
        Self {
            carrying_limit_half_pounds: None,
            ..self.clone()
        }
    }

    /// Returns the active character's carrying limit in half pounds, when configured.
    #[must_use]
    pub const fn carrying_limit_half_pounds(&self) -> Option<u32> {
        self.carrying_limit_half_pounds
    }

    fn item_weight(&self, item: &ContentId) -> Result<u32, InventoryError> {
        self.weights_half_pounds
            .get(item)
            .copied()
            .ok_or_else(|| InventoryError::MissingItemWeight(item.clone()))
    }
}

/// Runtime inventory using stack counts and unique instance identities.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Inventory {
    stacks: BTreeMap<ContentId, u32>,
    unique_items: BTreeMap<ItemInstanceId, ItemInstance>,
    quest_items: BTreeSet<ContentId>,
    capacity_slots: u16,
    next_instance_id: u64,
}

impl Default for Inventory {
    fn default() -> Self {
        Self::new(0)
    }
}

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

/// Equipped unique item identities grouped by their pack-defined slot.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Equipment {
    wand: Option<ItemInstanceId>,
    robe: Option<ItemInstanceId>,
    accessories: [Option<ItemInstanceId>; 2],
    utility: Option<ItemInstanceId>,
    familiar_gear: Option<ItemInstanceId>,
    #[serde(default)]
    weapon: Option<ItemInstanceId>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    offhand_weapon: Option<ItemInstanceId>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    shield: Option<ItemInstanceId>,
    #[serde(default)]
    attuned_items: BTreeSet<ItemInstanceId>,
}

impl Equipment {
    /// Equips an owned unique item and returns any item replaced in that slot.
    ///
    /// This compatibility method has no character context, so it only works for
    /// items without character requirements. Use [`Self::equip_with_character`]
    /// when a ruleset declares level, option, or feature requirements.
    ///
    /// # Errors
    ///
    /// Returns an error when the instance is not owned, has no inventory rules,
    /// is stackable, is not equippable, or is already equipped elsewhere.
    pub fn equip(
        &mut self,
        inventory: &Inventory,
        instance_id: ItemInstanceId,
        rules: &InventoryRules,
    ) -> Result<Option<ItemInstanceId>, InventoryError> {
        self.equip_with_character(inventory, instance_id, rules, None)
    }

    /// Equips an owned item after checking any content-defined character rules.
    ///
    /// # Errors
    ///
    /// Returns an error when the instance is not owned, is not equippable, or
    /// its character requirements are missing or unmet.
    pub fn equip_with_character(
        &mut self,
        inventory: &Inventory,
        instance_id: ItemInstanceId,
        rules: &InventoryRules,
        character: Option<&CharacterAggregate>,
    ) -> Result<Option<ItemInstanceId>, InventoryError> {
        self.equip_in_hand(inventory, instance_id, rules, character, false)
    }

    /// Equips a second light melee weapon while a different eligible weapon is held.
    ///
    /// # Errors
    ///
    /// Returns an error when either weapon is ineligible or normal equipment checks fail.
    pub fn equip_offhand_with_character(
        &mut self,
        inventory: &Inventory,
        instance_id: ItemInstanceId,
        rules: &InventoryRules,
        character: Option<&CharacterAggregate>,
    ) -> Result<Option<ItemInstanceId>, InventoryError> {
        self.equip_in_hand(inventory, instance_id, rules, character, true)
    }

    fn equip_in_hand(
        &mut self,
        inventory: &Inventory,
        instance_id: ItemInstanceId,
        rules: &InventoryRules,
        character: Option<&CharacterAggregate>,
        offhand: bool,
    ) -> Result<Option<ItemInstanceId>, InventoryError> {
        if self.contains(instance_id) {
            return Err(InventoryError::AlreadyEquipped(instance_id));
        }
        let instance = inventory
            .unique_items
            .get(&instance_id)
            .ok_or(InventoryError::InstanceNotFound(instance_id))?;
        let item_rules = required_item_rules(rules, &instance.definition_id)?;
        if item_rules.stack_limit.is_some() {
            return Err(InventoryError::NotUnique(instance.definition_id.clone()));
        }
        if !item_rules.equipment_requirements.is_empty() {
            let Some(character) = character else {
                return Err(InventoryError::MissingCharacterForEquipmentRequirements(
                    instance.definition_id.clone(),
                ));
            };
            if !item_rules
                .equipment_requirements
                .iter()
                .all(|requirement| character.satisfies(requirement))
            {
                return Err(InventoryError::EquipmentRequirementsNotMet(
                    instance.definition_id.clone(),
                ));
            }
        }
        if item_rules.requires_attunement && !self.attuned_items.contains(&instance_id) {
            return Err(InventoryError::ItemRequiresAttunement(instance_id));
        }
        let mut slot = item_rules
            .equipment_slot
            .ok_or_else(|| InventoryError::NotEquippable(instance.definition_id.clone()))?;
        if offhand {
            let main_is_eligible = self
                .weapon
                .and_then(|id| inventory.unique_items.get(&id))
                .is_some_and(|main| rules.is_offhand_eligible(&main.definition_id));
            if slot != EquipmentSlot::Weapon
                || !rules.is_offhand_eligible(&instance.definition_id)
                || !main_is_eligible
            {
                return Err(InventoryError::InvalidOffhandWeapon);
            }
            slot = EquipmentSlot::OffhandWeapon;
        } else if slot == EquipmentSlot::Weapon
            && self.offhand_weapon.is_some()
            && !rules.is_offhand_eligible(&instance.definition_id)
        {
            return Err(InventoryError::InvalidOffhandWeapon);
        }
        let main_requires_both_hands = self
            .weapon
            .and_then(|id| inventory.unique_items.get(&id))
            .is_some_and(|main| rules.is_two_handed(&main.definition_id));
        if (slot == EquipmentSlot::Shield
            && (self.offhand_weapon.is_some() || main_requires_both_hands))
            || (slot == EquipmentSlot::OffhandWeapon && self.shield.is_some())
            || (slot == EquipmentSlot::Weapon
                && rules.is_two_handed(&instance.definition_id)
                && self.shield.is_some())
        {
            return Err(InventoryError::HandsOccupied);
        }
        let replaced_instance = self.equipped_in(slot);
        let candidate_tags = rules
            .item_tags(&instance.definition_id)
            .cloned()
            .unwrap_or_default();
        for equipped_id in self.equipped_instances() {
            if Some(equipped_id) == replaced_instance {
                continue;
            }
            let equipped = inventory
                .unique_items
                .get(&equipped_id)
                .ok_or(InventoryError::InstanceNotFound(equipped_id))?;
            let equipped_rules = required_item_rules(rules, &equipped.definition_id)?;
            let equipped_tags = rules
                .item_tags(&equipped.definition_id)
                .cloned()
                .unwrap_or_default();
            let conflicts = item_rules
                .incompatible_equipment_tags
                .iter()
                .any(|tag| equipped_tags.contains(tag))
                || equipped_rules
                    .incompatible_equipment_tags
                    .iter()
                    .any(|tag| candidate_tags.contains(tag));
            if conflicts {
                return Err(InventoryError::IncompatibleEquipment {
                    item: instance.definition_id.clone(),
                    equipped_item: equipped.definition_id.clone(),
                });
            }
        }
        let slot_ref = self.slot_mut(slot);
        Ok(slot_ref.replace(instance_id))
    }

    /// Unequips an item and returns the slot it occupied.
    ///
    /// # Errors
    ///
    /// Returns [`InventoryError::NotEquipped`] when the instance is not worn.
    pub fn unequip(
        &mut self,
        instance_id: ItemInstanceId,
    ) -> Result<EquipmentSlot, InventoryError> {
        for slot in [
            EquipmentSlot::Wand,
            EquipmentSlot::Robe,
            EquipmentSlot::AccessoryOne,
            EquipmentSlot::AccessoryTwo,
            EquipmentSlot::Utility,
            EquipmentSlot::FamiliarGear,
            EquipmentSlot::Weapon,
            EquipmentSlot::OffhandWeapon,
            EquipmentSlot::Shield,
        ] {
            let slot_ref = self.slot_mut(slot);
            if *slot_ref == Some(instance_id) {
                *slot_ref = None;
                return Ok(slot);
            }
        }
        Err(InventoryError::NotEquipped(instance_id))
    }

    /// Returns the item currently equipped in a slot.
    #[must_use]
    pub fn equipped_in(&self, slot: EquipmentSlot) -> Option<ItemInstanceId> {
        match slot {
            EquipmentSlot::Wand => self.wand,
            EquipmentSlot::Robe => self.robe,
            EquipmentSlot::AccessoryOne => self.accessories[0],
            EquipmentSlot::AccessoryTwo => self.accessories[1],
            EquipmentSlot::Utility => self.utility,
            EquipmentSlot::FamiliarGear => self.familiar_gear,
            EquipmentSlot::Weapon => self.weapon,
            EquipmentSlot::OffhandWeapon => self.offhand_weapon,
            EquipmentSlot::Shield => self.shield,
        }
    }

    fn contains(&self, instance_id: ItemInstanceId) -> bool {
        [
            self.wand,
            self.robe,
            self.accessories[0],
            self.accessories[1],
            self.utility,
            self.familiar_gear,
            self.weapon,
            self.offhand_weapon,
            self.shield,
        ]
        .contains(&Some(instance_id))
    }

    /// Returns whether this instance currently occupies an equipment slot.
    #[must_use]
    pub fn contains_instance(&self, instance_id: ItemInstanceId) -> bool {
        self.contains(instance_id)
    }

    /// Returns the unique instances currently occupying equipment slots.
    pub fn equipped_instances(&self) -> impl Iterator<Item = ItemInstanceId> + '_ {
        [
            self.wand,
            self.robe,
            self.accessories[0],
            self.accessories[1],
            self.utility,
            self.familiar_gear,
            self.weapon,
            self.offhand_weapon,
            self.shield,
        ]
        .into_iter()
        .flatten()
    }

    /// Returns the unique item instances currently attuned to this character.
    #[must_use]
    pub const fn attuned_items(&self) -> &BTreeSet<ItemInstanceId> {
        &self.attuned_items
    }

    /// Attunes an owned unique item after checking its rules and the pack limit.
    ///
    /// # Errors
    ///
    /// Returns an error when the item is not owned, does not require
    /// attunement, its requirements fail, or the active pack has no remaining
    /// attunement capacity.
    pub fn attune(
        &mut self,
        inventory: &Inventory,
        instance_id: ItemInstanceId,
        rules: &InventoryRules,
        character: Option<&CharacterAggregate>,
    ) -> Result<(), InventoryError> {
        if self.attuned_items.contains(&instance_id) {
            return Err(InventoryError::ItemAlreadyAttuned(instance_id));
        }
        let instance = inventory
            .unique_items
            .get(&instance_id)
            .ok_or(InventoryError::InstanceNotFound(instance_id))?;
        let item_rules = required_item_rules(rules, &instance.definition_id)?;
        if item_rules.stack_limit.is_some() {
            return Err(InventoryError::NotUnique(instance.definition_id.clone()));
        }
        if !item_rules.requires_attunement {
            return Err(InventoryError::ItemDoesNotRequireAttunement(
                instance.definition_id.clone(),
            ));
        }
        let limit = rules
            .attunement_limit()
            .ok_or(InventoryError::AttunementUnavailable)?;
        if self.attuned_items.len() >= usize::from(limit) {
            return Err(InventoryError::AttunementLimitReached { limit });
        }
        if !item_rules.attunement_requirements.is_empty() {
            let Some(character) = character else {
                return Err(InventoryError::MissingCharacterForAttunementRequirements(
                    instance.definition_id.clone(),
                ));
            };
            if !item_rules
                .attunement_requirements
                .iter()
                .all(|requirement| character.satisfies(requirement))
            {
                return Err(InventoryError::AttunementRequirementsNotMet(
                    instance.definition_id.clone(),
                ));
            }
        }
        self.attuned_items.insert(instance_id);
        Ok(())
    }

    /// Ends attunement for one instance.
    ///
    /// # Errors
    ///
    /// Returns [`InventoryError::ItemNotAttuned`] when the instance is not
    /// currently attuned.
    pub fn unattune(&mut self, instance_id: ItemInstanceId) -> Result<(), InventoryError> {
        if self.attuned_items.remove(&instance_id) {
            Ok(())
        } else {
            Err(InventoryError::ItemNotAttuned(instance_id))
        }
    }

    fn slot_mut(&mut self, slot: EquipmentSlot) -> &mut Option<ItemInstanceId> {
        match slot {
            EquipmentSlot::Wand => &mut self.wand,
            EquipmentSlot::Robe => &mut self.robe,
            EquipmentSlot::AccessoryOne => &mut self.accessories[0],
            EquipmentSlot::AccessoryTwo => &mut self.accessories[1],
            EquipmentSlot::Utility => &mut self.utility,
            EquipmentSlot::FamiliarGear => &mut self.familiar_gear,
            EquipmentSlot::Weapon => &mut self.weapon,
            EquipmentSlot::OffhandWeapon => &mut self.offhand_weapon,
            EquipmentSlot::Shield => &mut self.shield,
        }
    }
}

/// Failures from stack, capacity, unique-item, and equipment operations.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum InventoryError {
    /// The active ruleset has no weight for an owned or requested item.
    #[error("item `{0}` has no configured weight")]
    MissingItemWeight(ContentId),
    /// An acquisition would exceed the character's carrying limit.
    #[error("carrying limit is {limit} half pounds, requested weight is {required}")]
    WeightExceeded {
        /// Maximum carried weight in half pounds.
        limit: u32,
        /// Resulting carried weight in half pounds.
        required: u64,
    },
    /// A ruleset declared an attunement capacity of zero.
    #[error("attunement capacity must be positive when configured")]
    InvalidAttunementLimit,
    /// The item has no matching rules in the active content pack.
    #[error("item `{0}` has no inventory rules")]
    MissingItemRules(ContentId),
    /// The item would exceed this inventory's capacity.
    #[error("inventory capacity {capacity} would be exceeded by {required} slots")]
    CapacityExceeded {
        /// Inventory capacity in slots.
        capacity: u16,
        /// Slots required after the attempted change.
        required: u64,
    },
    /// A stack exceeded the content-defined maximum quantity.
    #[error("item `{item}` stack limit is {limit}, requested quantity is {requested}")]
    StackLimitExceeded {
        /// Item whose stack is too large.
        item: ContentId,
        /// Maximum quantity allowed in the stack.
        limit: u32,
        /// Requested resulting quantity.
        requested: u32,
    },
    /// The requested quantity was zero.
    #[error("inventory quantity must be greater than zero")]
    InvalidQuantity,
    /// A stack operation targeted an item defined as a unique instance.
    #[error("item `{0}` is tracked as a unique instance")]
    NotStackable(ContentId),
    /// A unique-instance operation targeted a stackable item.
    #[error("item `{0}` is stackable and cannot be stored as a unique instance")]
    NotUnique(ContentId),
    /// The item definition declares no capacity cost.
    #[error("item `{0}` must use at least one capacity slot")]
    InvalidSlotCost(ContentId),
    /// A stackable item declares a zero stack limit.
    #[error("item `{0}` must have a positive stack limit")]
    InvalidStackLimit(ContentId),
    /// Tag compatibility was configured for an item that cannot be equipped.
    #[error("item `{0}` must be unique and equippable to declare equipment tag compatibility")]
    InvalidEquipmentCompatibility(ContentId),
    /// A generic removal targeted a protected quest item.
    #[error("quest item `{0}` cannot be removed by a generic inventory action")]
    QuestItemProtected(ContentId),
    /// The requested quantity exceeds the current stack.
    #[error("item `{item}` has {available} copies, cannot remove {requested}")]
    InsufficientQuantity {
        /// Item requested for removal.
        item: ContentId,
        /// Number of copies requested for removal.
        requested: u32,
        /// Number of copies currently owned.
        available: u32,
    },
    /// No item instance exists with the supplied identifier.
    #[error("item instance {0:?} is not owned")]
    InstanceNotFound(ItemInstanceId),
    /// The deterministic instance-ID counter cannot allocate another ID.
    #[error("unique item instance ID counter is exhausted")]
    InstanceIdExhausted,
    /// The requested item is still equipped and must be unequipped first.
    #[error("item instance {0:?} must be unequipped before it can be removed")]
    ItemEquipped(ItemInstanceId),
    /// The requested item is still attuned and must be unattuned first.
    #[error("item instance {0:?} must be unattuned before it can be removed")]
    ItemAttuned(ItemInstanceId),
    /// The instance is already equipped in another slot.
    #[error("item instance {0:?} is already equipped")]
    AlreadyEquipped(ItemInstanceId),
    /// The item definition does not provide an equipment slot.
    #[error("item `{0}` cannot be equipped")]
    NotEquippable(ContentId),
    /// A second weapon requires two distinct light melee weapons.
    #[error("offhand equipment requires two light melee weapons")]
    InvalidOffhandWeapon,
    /// A two-handed profile was assigned to an item without a unique weapon slot.
    #[error("two-handed equipment requires a unique weapon")]
    InvalidTwoHandedWeapon,
    /// The requested item conflicts with another item held in either hand.
    #[error("the required hand is occupied; unequip the other item first")]
    HandsOccupied,
    /// Character source data is required to evaluate an item's requirements.
    #[error("character data is required to equip item `{0}`")]
    MissingCharacterForEquipmentRequirements(ContentId),
    /// One or more content-defined character requirements failed.
    #[error("character does not meet the equipment requirements for item `{0}`")]
    EquipmentRequirementsNotMet(ContentId),
    /// The item conflicts with a tag on another equipped item.
    #[error("item `{item}` is incompatible with equipped item `{equipped_item}`")]
    IncompatibleEquipment {
        /// Item that was requested for equipping.
        item: ContentId,
        /// Currently equipped item that conflicts with it.
        equipped_item: ContentId,
    },
    /// The item requires attunement but is not attuned to this character.
    #[error("item instance {0:?} must be attuned before it can be equipped")]
    ItemRequiresAttunement(ItemInstanceId),
    /// The item does not declare an attunement requirement.
    #[error("item `{0}` does not require attunement")]
    ItemDoesNotRequireAttunement(ContentId),
    /// The active pack does not define attunement rules.
    #[error("the active ruleset does not define attunement")]
    AttunementUnavailable,
    /// Attunement requirements were configured for an item that does not use attunement.
    #[error("item `{0}` has attunement requirements but does not require attunement")]
    UnexpectedAttunementRequirements(ContentId),
    /// The character has already attuned the maximum number of items.
    #[error("attunement capacity {limit} has been reached")]
    AttunementLimitReached {
        /// Maximum number of simultaneously attuned instances.
        limit: u8,
    },
    /// Character source data is required to evaluate attunement requirements.
    #[error("character data is required to attune item `{0}`")]
    MissingCharacterForAttunementRequirements(ContentId),
    /// One or more attunement requirements failed.
    #[error("character does not meet the attunement requirements for item `{0}`")]
    AttunementRequirementsNotMet(ContentId),
    /// The requested item is already attuned.
    #[error("item instance {0:?} is already attuned")]
    ItemAlreadyAttuned(ItemInstanceId),
    /// The requested item is not currently attuned.
    #[error("item instance {0:?} is not attuned")]
    ItemNotAttuned(ItemInstanceId),
    /// The supplied item instance is not currently equipped.
    #[error("item instance {0:?} is not equipped")]
    NotEquipped(ItemInstanceId),
    /// Capacity arithmetic exceeded the supported integer range.
    #[error("inventory capacity calculation overflowed")]
    CapacityOverflow,
}

fn validate_item_rules(item: &ContentId, rules: &InventoryItemRules) -> Result<(), InventoryError> {
    if rules.equipment_slot == Some(EquipmentSlot::OffhandWeapon) {
        return Err(InventoryError::InvalidOffhandWeapon);
    }
    if rules.slot_cost == 0 {
        return Err(InventoryError::InvalidSlotCost(item.clone()));
    }
    if rules.stack_limit == Some(0) {
        return Err(InventoryError::InvalidStackLimit(item.clone()));
    }
    if !rules.incompatible_equipment_tags.is_empty()
        && (rules.stack_limit.is_some() || rules.equipment_slot.is_none())
    {
        return Err(InventoryError::InvalidEquipmentCompatibility(item.clone()));
    }
    Ok(())
}

fn required_item_rules<'a>(
    rules: &'a InventoryRules,
    item: &ContentId,
) -> Result<&'a InventoryItemRules, InventoryError> {
    let item_rules = rules
        .get(item)
        .ok_or_else(|| InventoryError::MissingItemRules(item.clone()))?;
    validate_item_rules(item, item_rules)?;
    Ok(item_rules)
}

fn add_capacity(used: u64, quantity: u32, slot_cost: u16) -> Result<u64, InventoryError> {
    used.checked_add(u64::from(quantity) * u64::from(slot_cost))
        .ok_or(InventoryError::CapacityOverflow)
}

#[cfg(test)]
mod tests {
    use super::{
        Equipment, EquipmentSlot, Inventory, InventoryError, InventoryItemRules, InventoryRules,
        ItemInstanceId, ItemQuality,
    };
    use crate::{CharacterAggregate, ContentId, RulePredicate};

    fn content_id(value: &str) -> ContentId {
        ContentId::new(value).expect("test IDs are valid")
    }

    fn stack_rules(limit: u32, slot_cost: u16, quest_item: bool) -> InventoryItemRules {
        InventoryItemRules {
            slot_cost,
            stack_limit: Some(limit),
            quest_item,
            equipment_slot: None,
            equipment_requirements: Vec::new(),
            requires_attunement: false,
            attunement_requirements: Vec::new(),
            incompatible_equipment_tags: std::collections::BTreeSet::new(),
        }
    }

    fn unique_rules(slot: EquipmentSlot, slot_cost: u16) -> InventoryItemRules {
        InventoryItemRules {
            slot_cost,
            stack_limit: None,
            quest_item: false,
            equipment_slot: Some(slot),
            equipment_requirements: Vec::new(),
            requires_attunement: false,
            attunement_requirements: Vec::new(),
            incompatible_equipment_tags: std::collections::BTreeSet::new(),
        }
    }

    #[test]
    fn stack_add_remove_and_capacity_should_use_content_slot_costs() {
        let item = content_id("item.potion");
        let mut rules = InventoryRules::new();
        rules
            .insert(item.clone(), stack_rules(10, 2, false))
            .unwrap();
        let mut inventory = Inventory::new(8);

        inventory.add_stack(item.clone(), 3, &rules).unwrap();
        assert_eq!(inventory.stacks().get(&item), Some(&3));
        assert_eq!(inventory.used_slots(&rules).unwrap(), 6);

        inventory.remove_stack(&item, 2, &rules).unwrap();
        assert_eq!(inventory.stacks().get(&item), Some(&1));
        assert_eq!(inventory.used_slots(&rules).unwrap(), 2);
    }

    #[test]
    fn stack_limit_or_capacity_rejection_should_not_mutate_inventory() {
        let item = content_id("item.potion");
        let mut rules = InventoryRules::new();
        rules
            .insert(item.clone(), stack_rules(3, 1, false))
            .unwrap();
        let mut inventory = Inventory::new(2);
        inventory.add_stack(item.clone(), 2, &rules).unwrap();

        assert!(matches!(
            inventory.add_stack(item.clone(), 1, &rules),
            Err(InventoryError::CapacityExceeded { .. })
        ));
        assert_eq!(inventory.stacks().get(&item), Some(&2));
        assert_eq!(inventory.used_slots(&rules).unwrap(), 2);
    }

    #[test]
    fn equipment_tag_compatibility_should_only_apply_to_unique_equipment() {
        let item = content_id("item.potion");
        let mut profile = stack_rules(10, 1, false);
        profile
            .incompatible_equipment_tags
            .insert(content_id("gear.focus"));
        let mut rules = InventoryRules::new();

        assert_eq!(
            rules.insert(item.clone(), profile),
            Err(InventoryError::InvalidEquipmentCompatibility(item))
        );
    }

    #[test]
    fn stack_limit_should_reject_without_removing_existing_quantity() {
        let item = content_id("item.potion");
        let mut rules = InventoryRules::new();
        rules
            .insert(item.clone(), stack_rules(2, 1, false))
            .unwrap();
        let mut inventory = Inventory::new(5);
        inventory.add_stack(item.clone(), 2, &rules).unwrap();

        assert!(matches!(
            inventory.add_stack(item.clone(), 1, &rules),
            Err(InventoryError::StackLimitExceeded { .. })
        ));
        assert_eq!(inventory.stacks().get(&item), Some(&2));
    }

    #[test]
    fn quest_stacks_cannot_be_removed_by_generic_inventory_actions() {
        let item = content_id("item.quest-letter");
        let mut rules = InventoryRules::new();
        rules.insert(item.clone(), stack_rules(1, 1, true)).unwrap();
        let mut inventory = Inventory::new(3);
        inventory.add_stack(item.clone(), 1, &rules).unwrap();

        assert_eq!(
            inventory.remove_stack(&item, 1, &rules),
            Err(InventoryError::QuestItemProtected(item.clone()))
        );
        assert_eq!(inventory.stacks().get(&item), Some(&1));
        assert!(inventory.quest_items().contains(&item));
    }

    #[test]
    fn unique_instances_get_deterministic_ids_and_can_be_equipped() {
        let wand = content_id("item.wand");
        let mut rules = InventoryRules::new();
        rules
            .insert(wand.clone(), unique_rules(EquipmentSlot::Wand, 1))
            .unwrap();
        let mut inventory = Inventory::new(2);
        let first = inventory
            .add_unique_item(wand.clone(), None, ItemQuality::Standard, None, &rules)
            .unwrap();
        let second = inventory
            .add_unique_item(
                wand,
                None,
                ItemQuality::Exceptional,
                Some("Starfall".to_owned()),
                &rules,
            )
            .unwrap();
        assert_eq!(first, ItemInstanceId(1));
        assert_eq!(second, ItemInstanceId(2));

        let mut equipment = Equipment::default();
        assert_eq!(equipment.equip(&inventory, first, &rules).unwrap(), None);
        assert_eq!(equipment.equipped_in(EquipmentSlot::Wand), Some(first));
        assert_eq!(
            equipment.equip(&inventory, second, &rules).unwrap(),
            Some(first)
        );
        assert_eq!(equipment.equipped_in(EquipmentSlot::Wand), Some(second));
        assert_eq!(equipment.unequip(second).unwrap(), EquipmentSlot::Wand);
        assert_eq!(equipment.equipped_in(EquipmentSlot::Wand), None);
    }

    #[test]
    fn weapon_equipment_uses_its_own_slot_and_unequips_cleanly() {
        let weapon = content_id("item.training-sword");
        let mut rules = InventoryRules::new();
        rules
            .insert(weapon.clone(), unique_rules(EquipmentSlot::Weapon, 1))
            .unwrap();
        let mut inventory = Inventory::new(1);
        let instance = inventory
            .add_unique_item(weapon, None, ItemQuality::Standard, None, &rules)
            .unwrap();
        let mut equipment = Equipment::default();

        equipment.equip(&inventory, instance, &rules).unwrap();

        assert_eq!(equipment.equipped_in(EquipmentSlot::Weapon), Some(instance));
        assert!(
            equipment
                .equipped_instances()
                .any(|equipped| equipped == instance)
        );
        assert_eq!(equipment.unequip(instance), Ok(EquipmentSlot::Weapon));
        assert_eq!(equipment.equipped_in(EquipmentSlot::Weapon), None);
    }

    #[test]
    fn legacy_equipment_save_defaults_to_no_weapon() {
        let legacy = r"(wand:None,robe:None,accessories:(None,None),utility:None,familiar_gear:None,attuned_items:[])";
        let equipment: Equipment =
            ron::from_str(legacy).expect("legacy equipment payload should deserialize");

        assert_eq!(equipment.equipped_in(EquipmentSlot::Weapon), None);
        assert_eq!(equipment.equipped_in(EquipmentSlot::Shield), None);
        assert!(equipment.equipped_instances().next().is_none());
    }

    #[test]
    fn shield_and_two_handed_weapons_respect_hand_occupancy() {
        let light = content_id("item.light");
        let heavy = content_id("item.two-handed");
        let shield = content_id("item.shield");
        let proficiency = content_id("test.proficiency.shields");
        let mut rules = InventoryRules::new();
        rules
            .insert(light.clone(), unique_rules(EquipmentSlot::Weapon, 1))
            .unwrap();
        rules
            .insert(heavy.clone(), unique_rules(EquipmentSlot::Weapon, 1))
            .unwrap();
        let mut shield_rules = unique_rules(EquipmentSlot::Shield, 1);
        shield_rules
            .equipment_requirements
            .push(RulePredicate::HasArmorProficiency(proficiency.clone()));
        rules.insert(shield.clone(), shield_rules).unwrap();
        rules.set_offhand_eligible(light.clone()).unwrap();
        rules.set_two_handed(heavy.clone()).unwrap();
        let mut inventory = Inventory::new(4);
        let mut add = |id| {
            inventory
                .add_unique_item(id, None, ItemQuality::Standard, None, &rules)
                .unwrap()
        };
        let first = add(light.clone());
        let second = add(light);
        let two_handed = add(heavy);
        let shield = add(shield);
        let mut character = CharacterAggregate::new(content_id("test.ruleset"), "test".to_owned());
        let mut equipment = Equipment::default();
        assert!(matches!(
            equipment.equip(&inventory, shield, &rules),
            Err(InventoryError::MissingCharacterForEquipmentRequirements(_))
        ));
        assert!(matches!(
            equipment.equip_with_character(&inventory, shield, &rules, Some(&character)),
            Err(InventoryError::EquipmentRequirementsNotMet(_))
        ));
        character
            .proficiencies
            .entry(crate::ProficiencyDomain::Armor)
            .or_default()
            .insert(proficiency);
        equipment.equip(&inventory, first, &rules).unwrap();
        equipment
            .equip_with_character(&inventory, shield, &rules, Some(&character))
            .unwrap();
        let before = equipment.clone();
        assert_eq!(
            equipment.equip_offhand_with_character(&inventory, second, &rules, Some(&character)),
            Err(InventoryError::HandsOccupied)
        );
        assert_eq!(
            equipment.equip(&inventory, two_handed, &rules),
            Err(InventoryError::HandsOccupied)
        );
        assert_eq!(equipment, before);
        equipment.unequip(shield).unwrap();
        equipment
            .equip_offhand_with_character(&inventory, second, &rules, Some(&character))
            .unwrap();
        assert_eq!(
            equipment.equip_with_character(&inventory, shield, &rules, Some(&character)),
            Err(InventoryError::HandsOccupied)
        );
        equipment.unequip(second).unwrap();
        equipment.equip(&inventory, two_handed, &rules).unwrap();
        assert_eq!(
            equipment.equip_with_character(&inventory, shield, &rules, Some(&character)),
            Err(InventoryError::HandsOccupied)
        );
        equipment.unequip(two_handed).unwrap();
        equipment
            .equip_with_character(&inventory, shield, &rules, Some(&character))
            .unwrap();
        assert_eq!(equipment.unequip(shield), Ok(EquipmentSlot::Shield));
    }

    #[test]
    fn equipment_compatibility_should_check_declared_tags_both_ways() {
        let wand = content_id("item.wand");
        let robe = content_id("item.robe");
        let wand_tag = content_id("gear.focus");
        let mut rules = InventoryRules::new();
        rules
            .insert(wand.clone(), unique_rules(EquipmentSlot::Wand, 1))
            .unwrap();
        let mut robe_rules = unique_rules(EquipmentSlot::Robe, 1);
        robe_rules
            .incompatible_equipment_tags
            .insert(wand_tag.clone());
        rules.insert(robe.clone(), robe_rules).unwrap();
        rules
            .set_item_tags(wand.clone(), [wand_tag].into())
            .unwrap();
        rules
            .set_item_tags(robe.clone(), std::collections::BTreeSet::new())
            .unwrap();

        let mut inventory = Inventory::new(4);
        let wand_instance = inventory
            .add_unique_item(wand, None, ItemQuality::Standard, None, &rules)
            .unwrap();
        let robe_instance = inventory
            .add_unique_item(robe.clone(), None, ItemQuality::Standard, None, &rules)
            .unwrap();
        let mut equipment = Equipment::default();
        equipment.equip(&inventory, robe_instance, &rules).unwrap();

        assert_eq!(
            equipment.equip(&inventory, wand_instance, &rules),
            Err(InventoryError::IncompatibleEquipment {
                item: content_id("item.wand"),
                equipped_item: robe.clone(),
            })
        );
        assert_eq!(
            equipment.equipped_in(EquipmentSlot::Robe),
            Some(robe_instance),
            "failed compatibility checks must leave equipment unchanged"
        );

        equipment.unequip(robe_instance).unwrap();
        equipment.equip(&inventory, wand_instance, &rules).unwrap();
        assert_eq!(
            equipment.equip(&inventory, robe_instance, &rules),
            Err(InventoryError::IncompatibleEquipment {
                item: robe,
                equipped_item: content_id("item.wand"),
            })
        );
    }

    #[test]
    fn replacing_an_item_in_its_slot_should_ignore_the_item_being_replaced() {
        let first_wand = content_id("item.wand.first");
        let second_wand = content_id("item.wand.second");
        let wand_tag = content_id("gear.focus");
        let mut first_rules = unique_rules(EquipmentSlot::Wand, 1);
        first_rules
            .incompatible_equipment_tags
            .insert(wand_tag.clone());
        let mut rules = InventoryRules::new();
        rules.insert(first_wand.clone(), first_rules).unwrap();
        rules
            .insert(second_wand.clone(), unique_rules(EquipmentSlot::Wand, 1))
            .unwrap();
        rules
            .set_item_tags(first_wand.clone(), std::collections::BTreeSet::new())
            .unwrap();
        rules.set_item_tags(second_wand, [wand_tag].into()).unwrap();

        let mut inventory = Inventory::new(3);
        let first = inventory
            .add_unique_item(first_wand, None, ItemQuality::Standard, None, &rules)
            .unwrap();
        let second = inventory
            .add_unique_item(
                content_id("item.wand.second"),
                None,
                ItemQuality::Standard,
                None,
                &rules,
            )
            .unwrap();
        let mut equipment = Equipment::default();
        equipment.equip(&inventory, first, &rules).unwrap();

        assert_eq!(equipment.equip(&inventory, second, &rules), Ok(Some(first)));
        assert_eq!(equipment.equipped_in(EquipmentSlot::Wand), Some(second));
    }

    #[test]
    fn failed_unique_item_capacity_check_does_not_consume_an_instance_id() {
        let wand = content_id("item.wand");
        let mut rules = InventoryRules::new();
        rules
            .insert(wand.clone(), unique_rules(EquipmentSlot::Wand, 2))
            .unwrap();
        let mut inventory = Inventory::new(1);

        assert!(matches!(
            inventory.add_unique_item(wand.clone(), None, ItemQuality::Standard, None, &rules),
            Err(InventoryError::CapacityExceeded { .. })
        ));
        rules
            .insert(wand.clone(), unique_rules(EquipmentSlot::Wand, 1))
            .unwrap();
        assert_eq!(
            inventory
                .add_unique_item(wand, None, ItemQuality::Standard, None, &rules)
                .unwrap(),
            ItemInstanceId(1)
        );
    }
}
