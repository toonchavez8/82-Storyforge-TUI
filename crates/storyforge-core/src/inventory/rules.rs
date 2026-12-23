//! Pack-defined item limits, weights, and equipment requirements.

use super::{
    BTreeMap, BTreeSet, ContentId, EquipmentSlot, InventoryError, InventoryItemRules,
    InventoryRules, validate_item_rules,
};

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

    pub(super) fn item_weight(&self, item: &ContentId) -> Result<u32, InventoryError> {
        self.weights_half_pounds
            .get(item)
            .copied()
            .ok_or_else(|| InventoryError::MissingItemWeight(item.clone()))
    }
}
