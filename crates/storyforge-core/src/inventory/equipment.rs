//! Equipment slots, compatibility, and attunement.

use crate::CharacterAggregate;

use super::{
    BTreeSet, Equipment, EquipmentSlot, Inventory, InventoryError, InventoryRules, ItemInstanceId,
    required_item_rules,
};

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
