use serde::{Deserialize, Serialize};

use crate::{
    CharacterAggregate, ContentId, Equipment, EquipmentSlot, Inventory, InventoryError,
    InventoryRules, ItemInstance, ItemInstanceId, ItemQuality, LootEntry, LootSelection, Money,
    PurchaseQuote, PurchaseReceipt, SaleQuote, SaleReceipt, Shop,
};

/// A request to change a character's inventory or equipment.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum ItemCommand {
    /// Move one creation grant into the runtime inventory as a unique item.
    ClaimStartingItem {
        /// Definition granted to the character during creation.
        item: ContentId,
    },
    /// Add copies of a stackable content item.
    AddStack {
        /// Item definition to add.
        item: ContentId,
        /// Number of copies to add.
        quantity: u32,
    },
    /// Remove copies from a stack that is not protected as a quest item.
    RemoveStack {
        /// Item definition to remove.
        item: ContentId,
        /// Number of copies to remove.
        quantity: u32,
    },
    /// Add a uniquely tracked item using the inventory's deterministic ID sequence.
    AddUniqueItem {
        /// Item definition to create.
        definition: ContentId,
        /// Initial charges for a charged item.
        charges: Option<u16>,
        /// Quality assigned to this instance.
        quality: ItemQuality,
        /// Optional player-authored display name.
        custom_name: Option<String>,
    },
    /// Remove an owned, unequipped, non-quest unique item.
    RemoveUniqueItem {
        /// Unique item instance to remove.
        instance: ItemInstanceId,
    },
    /// Consume one owned dose and apply its quality's configured effects.
    UseItem {
        /// Item instance to consume.
        instance: ItemInstanceId,
    },
    /// Equip an owned unique item in its content-defined slot.
    EquipItem {
        /// Unique item instance to equip.
        instance: ItemInstanceId,
    },
    /// Equip a second light melee weapon in the off hand.
    EquipOffhandWeapon {
        /// Unique weapon instance to equip.
        instance: ItemInstanceId,
    },
    /// Remove an equipped item from its slot.
    UnequipItem {
        /// Unique item instance to unequip.
        instance: ItemInstanceId,
    },
    /// Attune to an owned item using the active pack's rules.
    AttuneItem {
        /// Unique item instance to attune.
        instance: ItemInstanceId,
    },
    /// End attunement to an owned item.
    UnattuneItem {
        /// Unique item instance to unattune.
        instance: ItemInstanceId,
    },
    /// Purchase an item using an unmodified quote from a currently loaded shop.
    BuyItem {
        /// Revision-bound price and quantity quote from the shop.
        quote: PurchaseQuote,
    },
    /// Sell an allowed number of copies from a non-quest stack.
    SellStack {
        /// Revision-bound buyback quote from the shop.
        quote: SaleQuote,
    },
    /// Sell an owned unique item that is neither equipped nor attuned.
    SellUniqueItem {
        /// Revision-bound buyback quote for exactly one instance.
        quote: SaleQuote,
        /// Owned unique instance being sold.
        instance: ItemInstanceId,
    },
    /// Collect one active campaign loot container.
    TakeLoot {
        /// One-time loot source available in the current scene.
        container: ContentId,
    },
}

/// A serializable result of one item command.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum ItemEvent {
    /// A creation grant became a uniquely tracked runtime item.
    StartingItemClaimed {
        /// Definition removed from the character's starting grants.
        item: ContentId,
        /// Validated unique-item addition recorded for replay.
        addition: Box<ItemEvent>,
    },
    /// Copies were added after the full capacity and stack checks passed.
    StackAdded {
        /// Item definition that changed.
        item: ContentId,
        /// Stack count before the addition.
        previous_quantity: u32,
        /// Stack count after the addition.
        current_quantity: u32,
        /// Whether content protects this stack as a quest item.
        quest_item: bool,
    },
    /// Copies were removed after ownership and quest-item checks passed.
    StackRemoved {
        /// Item definition that changed.
        item: ContentId,
        /// Stack count before removal.
        previous_quantity: u32,
        /// Stack count after removal.
        current_quantity: u32,
    },
    /// A uniquely tracked item was added after capacity and content checks passed.
    UniqueItemAdded {
        /// Exact deterministic instance created by the command.
        instance: Box<ItemInstance>,
        /// Next-ID counter before the instance was allocated.
        previous_next_instance_id: u64,
        /// Next-ID counter after the instance was allocated.
        current_next_instance_id: u64,
        /// Whether generic removal must protect the instance as a quest item.
        quest_item: bool,
    },
    /// An owned, unequipped unique instance was removed.
    UniqueItemRemoved {
        /// Exact instance removed by the command.
        instance: Box<ItemInstance>,
    },
    /// One dose was consumed and its healing and optional condition applied.
    ItemUsed(Box<crate::ItemUseResolution>),
    /// One charged dose stabilized a downed creature.
    ItemStabilized(Box<crate::ItemStabilizationResolution>),
    /// One dose removed a spell-induced condition.
    ItemConditionRemoved(Box<crate::ItemConditionRemovalResolution>),
    /// A dose applied or refreshed a finite condition on the user.
    ItemTimedConditionApplied(Box<crate::ItemTimedConditionResolution>),
    /// An item was equipped, replacing the previous occupant of its slot.
    ItemEquipped {
        /// Unique item instance now equipped.
        instance: ItemInstanceId,
        /// Item instance displaced from the slot, if one was present.
        replaced: Option<ItemInstanceId>,
        /// Equipment before this command.
        previous_equipment: Box<Equipment>,
        /// Equipment after this command.
        current_equipment: Box<Equipment>,
    },
    /// An item was removed from its equipment slot.
    ItemUnequipped {
        /// Unique item instance removed from equipment.
        instance: ItemInstanceId,
        /// Slot the item occupied.
        slot: EquipmentSlot,
        /// Equipment before this command.
        previous_equipment: Box<Equipment>,
        /// Equipment after this command.
        current_equipment: Box<Equipment>,
    },
    /// Attunement changed after ownership, capacity, and character checks passed.
    ItemAttuned {
        /// Unique item instance now attuned.
        instance: ItemInstanceId,
        /// Equipment and attunement state before this command.
        previous_equipment: Box<Equipment>,
        /// Equipment and attunement state after this command.
        current_equipment: Box<Equipment>,
    },
    /// Attunement ended for one owned unique item.
    ItemUnattuned {
        /// Unique item instance no longer attuned.
        instance: ItemInstanceId,
        /// Equipment and attunement state before this command.
        previous_equipment: Box<Equipment>,
        /// Equipment and attunement state after this command.
        current_equipment: Box<Equipment>,
    },
    /// Money, stock, and inventory changed as one validated purchase.
    ItemPurchased {
        /// Current quote that authorized this purchase.
        quote: PurchaseQuote,
        /// Exact before/after currency and stock receipt.
        receipt: PurchaseReceipt,
        /// Inventory state before purchase.
        previous_inventory: Box<Inventory>,
        /// Inventory state after purchase.
        current_inventory: Box<Inventory>,
        /// Shop state before purchase.
        previous_shop: Box<Shop>,
        /// Shop state after purchase.
        current_shop: Box<Shop>,
    },
    /// Currency, shop stock, and inventory changed as one validated sale.
    ItemSold {
        /// Current quote that authorized this sale.
        quote: SaleQuote,
        /// Instance sold, or `None` when selling from a stack.
        instance: Option<ItemInstanceId>,
        /// Exact before/after currency and stock receipt.
        receipt: SaleReceipt,
        /// Inventory state before sale.
        previous_inventory: Box<Inventory>,
        /// Inventory state after sale.
        current_inventory: Box<Inventory>,
        /// Shop state before sale.
        previous_shop: Box<Shop>,
        /// Shop state after sale.
        current_shop: Box<Shop>,
    },
    /// A deterministic loot entry was collected atomically.
    LootClaimed {
        /// One-time campaign source collected by the player.
        container: ContentId,
        /// Selected table and random-stream cost.
        selection: LootSelection,
        /// Exact content entry that was granted.
        entry: Box<LootEntry>,
        /// Unique instance IDs created by this reward.
        created_instances: Vec<ItemInstanceId>,
        /// Inventory state before claim.
        previous_inventory: Box<Inventory>,
        /// Inventory state after claim.
        current_inventory: Box<Inventory>,
        /// Currency before claim.
        previous_balance: Money,
        /// Currency after claim.
        current_balance: Money,
    },
    /// The command was rejected before inventory or equipment changed.
    ItemCommandRejected {
        /// Player-safe reason for the rejection.
        reason: String,
    },
}

/// Validates one inventory or equipment command and returns its event without mutation.
#[must_use]
pub fn handle_item_command(
    inventory: &Inventory,
    equipment: &Equipment,
    rules: &InventoryRules,
    command: &ItemCommand,
) -> Vec<ItemEvent> {
    handle_item_command_with_character(inventory, equipment, rules, None, command)
}

/// Validates an item command against the optional ruleset-aware character.
///
/// This function does not mutate state. Equip commands evaluate each item's
/// configured character predicates; a missing character rejects an item that
/// declares such requirements.
#[must_use]
#[expect(
    clippy::too_many_lines,
    reason = "pure and root-only item operations share one exhaustive command dispatcher"
)]
pub fn handle_item_command_with_character(
    inventory: &Inventory,
    equipment: &Equipment,
    rules: &InventoryRules,
    character: Option<&CharacterAggregate>,
    command: &ItemCommand,
) -> Vec<ItemEvent> {
    match command {
        ItemCommand::ClaimStartingItem { item } => {
            if !character.is_some_and(|character| character.inventory.contains(item)) {
                return vec![ItemEvent::ItemCommandRejected {
                    reason: "the character has no remaining starting grant for this item"
                        .to_owned(),
                }];
            }
            let additions =
                add_unique_item_event(inventory, rules, item, None, ItemQuality::Standard, None);
            additions
                .into_iter()
                .map(|addition| match addition {
                    ItemEvent::UniqueItemAdded { .. } => ItemEvent::StartingItemClaimed {
                        item: item.clone(),
                        addition: Box::new(addition),
                    },
                    other => other,
                })
                .collect()
        }
        ItemCommand::AddStack { item, quantity } => {
            let previous_quantity = inventory.stacks().get(item).copied().unwrap_or_default();
            let mut current_inventory = inventory.clone();
            match current_inventory.add_stack(item.clone(), *quantity, rules) {
                Ok(()) => vec![ItemEvent::StackAdded {
                    item: item.clone(),
                    previous_quantity,
                    current_quantity: current_inventory
                        .stacks()
                        .get(item)
                        .copied()
                        .unwrap_or_default(),
                    quest_item: rules.get(item).is_some_and(|profile| profile.quest_item),
                }],
                Err(error) => rejected(&error),
            }
        }
        ItemCommand::RemoveStack { item, quantity } => {
            let previous_quantity = inventory.stacks().get(item).copied().unwrap_or_default();
            let mut current_inventory = inventory.clone();
            match current_inventory.remove_stack(item, *quantity, rules) {
                Ok(()) => vec![ItemEvent::StackRemoved {
                    item: item.clone(),
                    previous_quantity,
                    current_quantity: current_inventory
                        .stacks()
                        .get(item)
                        .copied()
                        .unwrap_or_default(),
                }],
                Err(error) => rejected(&error),
            }
        }
        ItemCommand::AddUniqueItem {
            definition,
            charges,
            quality,
            custom_name,
        } => add_unique_item_event(
            inventory,
            rules,
            definition,
            *charges,
            *quality,
            custom_name.as_deref(),
        ),
        ItemCommand::RemoveUniqueItem { instance } => {
            remove_unique_item_event(inventory, equipment, rules, *instance)
        }
        ItemCommand::EquipItem { instance } | ItemCommand::EquipOffhandWeapon { instance } => {
            let mut current_equipment = equipment.clone();
            let result = if matches!(command, ItemCommand::EquipOffhandWeapon { .. }) {
                current_equipment
                    .equip_offhand_with_character(inventory, *instance, rules, character)
            } else {
                current_equipment.equip_with_character(inventory, *instance, rules, character)
            };
            match result {
                Ok(replaced) => vec![ItemEvent::ItemEquipped {
                    instance: *instance,
                    replaced,
                    previous_equipment: Box::new(equipment.clone()),
                    current_equipment: Box::new(current_equipment),
                }],
                Err(error) => rejected(&error),
            }
        }
        ItemCommand::UnequipItem { instance } => {
            let mut current_equipment = equipment.clone();
            match current_equipment.unequip(*instance) {
                Ok(slot) => vec![ItemEvent::ItemUnequipped {
                    instance: *instance,
                    slot,
                    previous_equipment: Box::new(equipment.clone()),
                    current_equipment: Box::new(current_equipment),
                }],
                Err(error) => rejected(&error),
            }
        }
        ItemCommand::AttuneItem { instance } => {
            let mut current_equipment = equipment.clone();
            match current_equipment.attune(inventory, *instance, rules, character) {
                Ok(()) => vec![ItemEvent::ItemAttuned {
                    instance: *instance,
                    previous_equipment: Box::new(equipment.clone()),
                    current_equipment: Box::new(current_equipment),
                }],
                Err(error) => rejected(&error),
            }
        }
        ItemCommand::UnattuneItem { instance } => {
            unattune_item_event(inventory, equipment, rules, *instance)
        }
        ItemCommand::BuyItem { .. } => vec![ItemEvent::ItemCommandRejected {
            reason: "shop purchases require the root game state".to_owned(),
        }],
        ItemCommand::SellStack { .. } | ItemCommand::SellUniqueItem { .. } => {
            vec![ItemEvent::ItemCommandRejected {
                reason: "shop sales require the root game state".to_owned(),
            }]
        }
        ItemCommand::TakeLoot { .. } => vec![ItemEvent::ItemCommandRejected {
            reason: "loot claims require the root game state and loaded campaign content"
                .to_owned(),
        }],
        ItemCommand::UseItem { .. } => vec![ItemEvent::ItemCommandRejected {
            reason: "item use requires the root game state and loaded ruleset".to_owned(),
        }],
    }
}

fn add_unique_item_event(
    inventory: &Inventory,
    rules: &InventoryRules,
    definition: &ContentId,
    charges: Option<u16>,
    quality: ItemQuality,
    custom_name: Option<&str>,
) -> Vec<ItemEvent> {
    let previous_next_instance_id = inventory.next_instance_id();
    let mut current_inventory = inventory.clone();
    match current_inventory.add_unique_item(
        definition.clone(),
        charges,
        quality,
        custom_name.map(str::to_owned),
        rules,
    ) {
        Ok(instance_id) => {
            let Some(instance) = current_inventory.unique_items().get(&instance_id) else {
                return rejected(&InventoryError::InstanceNotFound(instance_id));
            };
            vec![ItemEvent::UniqueItemAdded {
                instance: Box::new(instance.clone()),
                previous_next_instance_id,
                current_next_instance_id: current_inventory.next_instance_id(),
                quest_item: rules
                    .get(definition)
                    .is_some_and(|profile| profile.quest_item),
            }]
        }
        Err(error) => rejected(&error),
    }
}

fn remove_unique_item_event(
    inventory: &Inventory,
    equipment: &Equipment,
    rules: &InventoryRules,
    instance: ItemInstanceId,
) -> Vec<ItemEvent> {
    if equipment.contains_instance(instance) {
        return rejected(&InventoryError::ItemEquipped(instance));
    }
    if equipment.attuned_items().contains(&instance) {
        return rejected(&InventoryError::ItemAttuned(instance));
    }
    let mut current_inventory = inventory.clone();
    match current_inventory.remove_unique_item(instance, rules) {
        Ok(removed) => vec![ItemEvent::UniqueItemRemoved {
            instance: Box::new(removed),
        }],
        Err(error) => rejected(&error),
    }
}

fn unattune_item_event(
    inventory: &Inventory,
    equipment: &Equipment,
    rules: &InventoryRules,
    instance: ItemInstanceId,
) -> Vec<ItemEvent> {
    let Some(owned) = inventory.unique_items().get(&instance) else {
        return rejected(&InventoryError::InstanceNotFound(instance));
    };
    let Some(item_rules) = rules.get(&owned.definition_id) else {
        return rejected(&InventoryError::MissingItemRules(
            owned.definition_id.clone(),
        ));
    };
    if !item_rules.requires_attunement {
        return rejected(&InventoryError::ItemDoesNotRequireAttunement(
            owned.definition_id.clone(),
        ));
    }
    let mut current_equipment = equipment.clone();
    match current_equipment.unattune(instance) {
        Ok(()) => vec![ItemEvent::ItemUnattuned {
            instance,
            previous_equipment: Box::new(equipment.clone()),
            current_equipment: Box::new(current_equipment),
        }],
        Err(error) => rejected(&error),
    }
}

fn rejected(error: &InventoryError) -> Vec<ItemEvent> {
    vec![ItemEvent::ItemCommandRejected {
        reason: error.to_string(),
    }]
}

/// Applies a single validated item event when its recorded prior state matches.
///
/// Rejected, stale, or malformed event batches leave inventory and equipment unchanged.
/// This compatibility helper uses empty item rules; use
/// [`apply_item_events_with_rules`] for pack-defined unique-item events.
pub fn apply_item_events(
    inventory: &mut Inventory,
    equipment: &mut Equipment,
    events: &[ItemEvent],
) {
    apply_item_events_with_rules(inventory, equipment, &InventoryRules::default(), events);
}

/// Applies item events using the active pack's inventory rules.
///
/// Use this variant for events that create or remove unique items, since replay
/// must recheck content rules and capacity before changing the inventory.
pub fn apply_item_events_with_rules(
    inventory: &mut Inventory,
    equipment: &mut Equipment,
    rules: &InventoryRules,
    events: &[ItemEvent],
) {
    apply_item_events_with_character(inventory, equipment, rules, None, events);
}

/// Applies one item event after rechecking character-dependent equipment rules.
///
/// Stale, rejected, malformed, or no longer eligible equipment events leave
/// inventory and equipment unchanged. Use this during root event replay so the
/// same loaded character and item rules govern command handling and application.
/// Apply starting grants with [`apply_starting_item_claim`], which also updates
/// the character's grant list.
#[expect(
    clippy::too_many_lines,
    reason = "the event reducer keeps item and equipment replay transitions auditable in one table"
)]
pub fn apply_item_events_with_character(
    inventory: &mut Inventory,
    equipment: &mut Equipment,
    rules: &InventoryRules,
    character: Option<&CharacterAggregate>,
    events: &[ItemEvent],
) {
    let [event] = events else {
        return;
    };
    match event {
        ItemEvent::StackAdded {
            item,
            previous_quantity,
            current_quantity,
            quest_item,
        } => {
            if current_quantity > previous_quantity {
                inventory.apply_stack_quantity_from_event(
                    item,
                    *previous_quantity,
                    *current_quantity,
                    *quest_item,
                    rules,
                );
            }
        }
        ItemEvent::StackRemoved {
            item,
            previous_quantity,
            current_quantity,
        } => {
            if current_quantity < previous_quantity {
                inventory.apply_stack_quantity_from_event(
                    item,
                    *previous_quantity,
                    *current_quantity,
                    false,
                    rules,
                );
            }
        }
        ItemEvent::UniqueItemAdded {
            instance,
            previous_next_instance_id,
            current_next_instance_id,
            quest_item,
        } => {
            inventory.apply_unique_item_from_event(
                instance,
                *previous_next_instance_id,
                *current_next_instance_id,
                *quest_item,
                rules,
            );
        }
        ItemEvent::UniqueItemRemoved { instance } => {
            if !equipment.contains_instance(instance.instance_id)
                && !equipment.attuned_items().contains(&instance.instance_id)
            {
                inventory.apply_unique_item_removal_from_event(instance, rules);
            }
        }
        ItemEvent::StartingItemClaimed { .. }
        | ItemEvent::ItemCommandRejected { .. }
        | ItemEvent::ItemPurchased { .. }
        | ItemEvent::ItemSold { .. }
        | ItemEvent::ItemUsed(_)
        | ItemEvent::ItemStabilized(_)
        | ItemEvent::ItemConditionRemoved(_)
        | ItemEvent::ItemTimedConditionApplied(_)
        | ItemEvent::LootClaimed { .. } => {}
        ItemEvent::ItemEquipped {
            instance,
            replaced,
            previous_equipment,
            current_equipment,
        } => {
            if equipment == previous_equipment.as_ref() {
                let mut replayed = equipment.clone();
                let result = if current_equipment.equipped_in(EquipmentSlot::OffhandWeapon)
                    == Some(*instance)
                {
                    replayed.equip_offhand_with_character(inventory, *instance, rules, character)
                } else {
                    replayed.equip_with_character(inventory, *instance, rules, character)
                };
                if result.is_ok_and(|replaced_now| replaced_now == *replaced)
                    && &replayed == current_equipment.as_ref()
                {
                    *equipment = replayed;
                }
            }
        }
        ItemEvent::ItemUnequipped {
            instance,
            slot,
            previous_equipment,
            current_equipment,
        } => {
            if equipment == previous_equipment.as_ref()
                && inventory.unique_items().contains_key(instance)
            {
                let mut replayed = equipment.clone();
                if replayed
                    .unequip(*instance)
                    .is_ok_and(|slot_now| slot_now == *slot)
                    && &replayed == current_equipment.as_ref()
                {
                    *equipment = replayed;
                }
            }
        }
        ItemEvent::ItemAttuned {
            instance,
            previous_equipment,
            current_equipment,
        } => {
            if equipment == previous_equipment.as_ref() {
                let mut replayed = equipment.clone();
                if replayed
                    .attune(inventory, *instance, rules, character)
                    .is_ok()
                    && &replayed == current_equipment.as_ref()
                {
                    *equipment = replayed;
                }
            }
        }
        ItemEvent::ItemUnattuned {
            instance,
            previous_equipment,
            current_equipment,
        } => {
            let is_owned_attunable_item = inventory
                .unique_items()
                .get(instance)
                .and_then(|owned| rules.get(&owned.definition_id))
                .is_some_and(|profile| profile.requires_attunement);
            if equipment == previous_equipment.as_ref() && is_owned_attunable_item {
                let mut replayed = equipment.clone();
                if replayed.unattune(*instance).is_ok() && &replayed == current_equipment.as_ref() {
                    *equipment = replayed;
                }
            }
        }
    }
}

/// Replays a starting grant transfer when its recorded addition still matches.
///
/// Invalid or stale events leave the character and inventory unchanged.
pub fn apply_starting_item_claim(
    inventory: &mut Inventory,
    equipment: &mut Equipment,
    rules: &InventoryRules,
    character: &mut CharacterAggregate,
    event: &ItemEvent,
) {
    let ItemEvent::StartingItemClaimed { item, addition } = event else {
        return;
    };
    let expected = handle_item_command_with_character(
        inventory,
        equipment,
        rules,
        Some(character),
        &ItemCommand::ClaimStartingItem { item: item.clone() },
    );
    if expected.as_slice() != std::slice::from_ref(event) {
        return;
    }
    let Some(index) = character.inventory.iter().position(|grant| grant == item) else {
        return;
    };
    apply_item_events_with_character(
        inventory,
        equipment,
        rules,
        Some(character),
        std::slice::from_ref(addition.as_ref()),
    );
    character.inventory.remove(index);
}

#[cfg(test)]
mod tests {
    use super::{
        ItemCommand, ItemEvent, apply_item_events_with_character, apply_item_events_with_rules,
        handle_item_command, handle_item_command_with_character,
    };
    use crate::{
        CharacterAggregate, ContentId, Equipment, EquipmentSlot, Inventory, InventoryItemRules,
        InventoryRules, ItemQuality, RulePredicate,
    };

    fn id(value: &str) -> ContentId {
        ContentId::new(value).expect("test IDs are valid")
    }

    fn rules() -> InventoryRules {
        let mut rules = InventoryRules::new();
        rules
            .insert(
                id("academy.item.parchment"),
                InventoryItemRules {
                    slot_cost: 1,
                    stack_limit: Some(10),
                    quest_item: false,
                    equipment_slot: None,
                    equipment_requirements: Vec::new(),
                    requires_attunement: false,
                    attunement_requirements: Vec::new(),
                    incompatible_equipment_tags: std::collections::BTreeSet::new(),
                },
            )
            .expect("test item rules are valid");
        rules
            .insert(
                id("academy.item.wand"),
                InventoryItemRules {
                    slot_cost: 1,
                    stack_limit: None,
                    quest_item: false,
                    equipment_slot: Some(EquipmentSlot::Wand),
                    equipment_requirements: Vec::new(),
                    requires_attunement: false,
                    attunement_requirements: Vec::new(),
                    incompatible_equipment_tags: std::collections::BTreeSet::new(),
                },
            )
            .expect("test equipment rules are valid");
        rules
            .insert(
                id("academy.item.quest-relic"),
                crate::InventoryItemRules {
                    slot_cost: 1,
                    stack_limit: None,
                    quest_item: true,
                    equipment_slot: None,
                    equipment_requirements: Vec::new(),
                    requires_attunement: false,
                    attunement_requirements: Vec::new(),
                    incompatible_equipment_tags: std::collections::BTreeSet::new(),
                },
            )
            .expect("test quest-item rules are valid");
        rules
    }

    #[test]
    fn starting_grants_transfer_once_and_replay_only_valid_claims() {
        let rules = rules();
        let item = id("academy.item.wand");
        let mut character = CharacterAggregate::new(id("academy.rules"), "fingerprint".to_owned());
        character.inventory.push(item.clone());
        let mut inventory = Inventory::new(1);
        let mut equipment = Equipment::default();
        let command = ItemCommand::ClaimStartingItem { item: item.clone() };
        let events = handle_item_command_with_character(
            &inventory,
            &equipment,
            &rules,
            Some(&character),
            &command,
        );
        let [event @ ItemEvent::StartingItemClaimed { .. }] = events.as_slice() else {
            panic!("expected a starting grant transfer");
        };
        let mut forged = event.clone();
        if let ItemEvent::StartingItemClaimed { item, .. } = &mut forged {
            *item = id("academy.item.quest-relic");
        }
        super::apply_starting_item_claim(
            &mut inventory,
            &mut equipment,
            &rules,
            &mut character,
            &forged,
        );
        assert!(inventory.unique_items().is_empty());
        assert_eq!(character.inventory.as_slice(), std::slice::from_ref(&item));
        super::apply_starting_item_claim(
            &mut inventory,
            &mut equipment,
            &rules,
            &mut character,
            event,
        );
        assert!(character.inventory.is_empty());
        assert_eq!(inventory.unique_items().len(), 1);
        assert!(matches!(
            handle_item_command_with_character(
                &inventory,
                &equipment,
                &rules,
                Some(&character),
                &command
            )
            .as_slice(),
            [ItemEvent::ItemCommandRejected { .. }]
        ));
        let transferred = inventory.clone();
        super::apply_starting_item_claim(
            &mut inventory,
            &mut equipment,
            &rules,
            &mut character,
            event,
        );
        assert_eq!(inventory, transferred);
    }

    #[test]
    fn add_stack_should_emit_and_apply_a_validated_inventory_change() {
        let rules = rules();
        let mut inventory = Inventory::new(4);
        let mut equipment = Equipment::default();
        let events = handle_item_command(
            &inventory,
            &equipment,
            &rules,
            &ItemCommand::AddStack {
                item: id("academy.item.parchment"),
                quantity: 2,
            },
        );

        assert!(matches!(
            events.as_slice(),
            [ItemEvent::StackAdded {
                previous_quantity: 0,
                current_quantity: 2,
                ..
            }]
        ));
        apply_item_events_with_rules(&mut inventory, &mut equipment, &rules, &events);

        assert_eq!(
            inventory.stacks().get(&id("academy.item.parchment")),
            Some(&2)
        );
    }

    #[test]
    fn rejected_stack_command_should_not_change_inventory() {
        let rules = rules();
        let mut inventory = Inventory::new(1);
        let mut equipment = Equipment::default();
        let events = handle_item_command(
            &inventory,
            &equipment,
            &rules,
            &ItemCommand::AddStack {
                item: id("academy.item.parchment"),
                quantity: 2,
            },
        );

        assert!(matches!(
            events.as_slice(),
            [ItemEvent::ItemCommandRejected { .. }]
        ));
        apply_item_events_with_rules(&mut inventory, &mut equipment, &rules, &events);

        assert!(inventory.stacks().is_empty());
    }

    #[test]
    fn remove_stack_should_emit_and_apply_a_validated_inventory_change() {
        let rules = rules();
        let item = id("academy.item.parchment");
        let mut inventory = Inventory::new(4);
        let mut equipment = Equipment::default();
        inventory
            .add_stack(item.clone(), 3, &rules)
            .expect("initial stack fits");
        let events = handle_item_command(
            &inventory,
            &equipment,
            &rules,
            &ItemCommand::RemoveStack {
                item: item.clone(),
                quantity: 1,
            },
        );

        assert!(matches!(
            events.as_slice(),
            [ItemEvent::StackRemoved {
                previous_quantity: 3,
                current_quantity: 2,
                ..
            }]
        ));
        apply_item_events_with_rules(&mut inventory, &mut equipment, &rules, &events);

        assert_eq!(inventory.stacks().get(&item), Some(&2));
    }

    #[test]
    fn unique_item_commands_should_allocate_deterministic_ids_and_apply_atomically() {
        let rules = rules();
        let wand = id("academy.item.wand");
        let mut inventory = Inventory::new(2);
        let mut equipment = Equipment::default();
        let add_events = handle_item_command(
            &inventory,
            &equipment,
            &rules,
            &ItemCommand::AddUniqueItem {
                definition: wand.clone(),
                charges: Some(3),
                quality: ItemQuality::Exceptional,
                custom_name: Some("Ash-and-phoenix wand".to_owned()),
            },
        );

        assert!(matches!(
            add_events.as_slice(),
            [ItemEvent::UniqueItemAdded {
                instance,
                previous_next_instance_id: 1,
                current_next_instance_id: 2,
                quest_item: false,
            }] if instance.instance_id.0 == 1
                && instance.definition_id == wand
                && instance.charges == Some(3)
                && instance.quality == ItemQuality::Exceptional
        ));
        apply_item_events_with_rules(&mut inventory, &mut equipment, &rules, &add_events);

        assert_eq!(inventory.unique_items().len(), 1);
        assert_eq!(inventory.next_instance_id(), 2);
        let instance = inventory
            .unique_items()
            .values()
            .next()
            .expect("the unique wand was added")
            .clone();
        assert_eq!(
            instance.custom_name.as_deref(),
            Some("Ash-and-phoenix wand")
        );

        let remove_events = handle_item_command(
            &inventory,
            &equipment,
            &rules,
            &ItemCommand::RemoveUniqueItem {
                instance: instance.instance_id,
            },
        );
        assert!(matches!(
            remove_events.as_slice(),
            [ItemEvent::UniqueItemRemoved { instance: removed }]
                if removed.as_ref() == &instance
        ));
        apply_item_events_with_rules(&mut inventory, &mut equipment, &rules, &remove_events);
        assert!(inventory.unique_items().is_empty());
        assert_eq!(inventory.next_instance_id(), 2);
    }

    #[test]
    fn unique_item_events_should_reject_stale_or_over_capacity_replays() {
        let rules = rules();
        let initial = Inventory::new(1);
        let equipment = Equipment::default();
        let add_events = handle_item_command(
            &initial,
            &equipment,
            &rules,
            &ItemCommand::AddUniqueItem {
                definition: id("academy.item.wand"),
                charges: None,
                quality: ItemQuality::Standard,
                custom_name: None,
            },
        );

        let mut full_inventory = Inventory::new(1);
        full_inventory
            .add_stack(id("academy.item.parchment"), 1, &rules)
            .expect("the parchment fills inventory capacity");
        let mut full_equipment = Equipment::default();
        apply_item_events_with_rules(
            &mut full_inventory,
            &mut full_equipment,
            &rules,
            &add_events,
        );
        assert!(full_inventory.unique_items().is_empty());
        assert_eq!(full_inventory.stacks().len(), 1);

        let mut advanced_inventory = Inventory::new(1);
        advanced_inventory
            .add_unique_item(
                id("academy.item.wand"),
                None,
                ItemQuality::Standard,
                None,
                &rules,
            )
            .expect("the newer inventory already allocated the first ID");
        let mut advanced_equipment = Equipment::default();
        apply_item_events_with_rules(
            &mut advanced_inventory,
            &mut advanced_equipment,
            &rules,
            &add_events,
        );
        assert_eq!(advanced_inventory.unique_items().len(), 1);
        assert_eq!(advanced_inventory.next_instance_id(), 2);
    }

    #[test]
    fn unique_item_removal_should_reject_equipped_and_quest_items() {
        let rules = rules();
        let mut inventory = Inventory::new(4);
        let wand = inventory
            .add_unique_item(
                id("academy.item.wand"),
                None,
                ItemQuality::Standard,
                None,
                &rules,
            )
            .expect("the wand fits");
        let relic = inventory
            .add_unique_item(
                id("academy.item.quest-relic"),
                None,
                ItemQuality::Standard,
                None,
                &rules,
            )
            .expect("the quest relic fits");
        let mut equipment = Equipment::default();
        equipment
            .equip(&inventory, wand, &rules)
            .expect("the wand can be equipped");

        for instance in [wand, relic] {
            let events = handle_item_command(
                &inventory,
                &equipment,
                &rules,
                &ItemCommand::RemoveUniqueItem { instance },
            );
            assert!(matches!(
                events.as_slice(),
                [ItemEvent::ItemCommandRejected { .. }]
            ));
            apply_item_events_with_rules(&mut inventory, &mut equipment, &rules, &events);
        }

        assert_eq!(inventory.unique_items().len(), 2);
    }

    #[test]
    fn stale_stack_event_should_not_overwrite_a_newer_inventory() {
        let rules = rules();
        let initial = Inventory::new(4);
        let equipment = Equipment::default();
        let events = handle_item_command(
            &initial,
            &equipment,
            &rules,
            &ItemCommand::AddStack {
                item: id("academy.item.parchment"),
                quantity: 1,
            },
        );
        let mut newer = Inventory::new(4);
        newer
            .add_stack(id("academy.item.parchment"), 3, &rules)
            .expect("newer inventory is valid");

        let mut newer_equipment = Equipment::default();
        apply_item_events_with_rules(&mut newer, &mut newer_equipment, &rules, &events);

        assert_eq!(newer.stacks().get(&id("academy.item.parchment")), Some(&3));
    }

    #[test]
    fn equip_and_unequip_commands_should_apply_slot_changes_through_events() {
        let rules = rules();
        let mut inventory = Inventory::new(4);
        let instance = inventory
            .add_unique_item(
                id("academy.item.wand"),
                None,
                ItemQuality::Standard,
                None,
                &rules,
            )
            .expect("unique wand fits");
        let mut equipment = Equipment::default();
        let equip_events = handle_item_command(
            &inventory,
            &equipment,
            &rules,
            &ItemCommand::EquipItem { instance },
        );

        assert!(matches!(
            equip_events.as_slice(),
            [ItemEvent::ItemEquipped { replaced: None, .. }]
        ));
        apply_item_events_with_rules(&mut inventory, &mut equipment, &rules, &equip_events);
        assert_eq!(equipment.equipped_in(EquipmentSlot::Wand), Some(instance));

        let unequip_events = handle_item_command(
            &inventory,
            &equipment,
            &rules,
            &ItemCommand::UnequipItem { instance },
        );
        assert!(matches!(
            unequip_events.as_slice(),
            [ItemEvent::ItemUnequipped {
                slot: EquipmentSlot::Wand,
                ..
            }]
        ));
        apply_item_events_with_rules(&mut inventory, &mut equipment, &rules, &unequip_events);

        assert_eq!(equipment.equipped_in(EquipmentSlot::Wand), None);
    }

    #[test]
    fn offhand_equipment_requires_two_eligible_instances_and_replays() {
        let mut rules = rules();
        let light = id("academy.item.light-weapon");
        let heavy = id("academy.item.heavy-weapon");
        let profile = crate::InventoryItemRules {
            slot_cost: 1,
            stack_limit: None,
            quest_item: false,
            equipment_slot: Some(EquipmentSlot::Weapon),
            equipment_requirements: Vec::new(),
            requires_attunement: false,
            attunement_requirements: Vec::new(),
            incompatible_equipment_tags: std::collections::BTreeSet::new(),
        };
        rules.insert(light.clone(), profile.clone()).unwrap();
        rules.insert(heavy.clone(), profile).unwrap();
        rules.set_offhand_eligible(light.clone()).unwrap();
        let mut inventory = Inventory::new(4);
        let mut add = |item| {
            inventory
                .add_unique_item(item, None, ItemQuality::Standard, None, &rules)
                .unwrap()
        };
        let first = add(light.clone());
        let second = add(light);
        let heavy = add(heavy);
        let mut equipment = Equipment::default();
        let rejected = handle_item_command(
            &inventory,
            &equipment,
            &rules,
            &ItemCommand::EquipOffhandWeapon { instance: second },
        );
        assert!(matches!(
            rejected.as_slice(),
            [ItemEvent::ItemCommandRejected { .. }]
        ));
        equipment.equip(&inventory, first, &rules).unwrap();
        let rejected = handle_item_command(
            &inventory,
            &equipment,
            &rules,
            &ItemCommand::EquipOffhandWeapon { instance: heavy },
        );
        assert!(matches!(
            rejected.as_slice(),
            [ItemEvent::ItemCommandRejected { .. }]
        ));
        let before = equipment.clone();
        let events = handle_item_command(
            &inventory,
            &equipment,
            &rules,
            &ItemCommand::EquipOffhandWeapon { instance: second },
        );
        let encoded = ron::to_string(&events).unwrap();
        let events: Vec<ItemEvent> = ron::from_str(&encoded).unwrap();
        apply_item_events_with_rules(&mut inventory, &mut equipment, &rules, &events);
        assert_eq!(equipment.equipped_in(EquipmentSlot::Weapon), Some(first));
        assert_eq!(
            equipment.equipped_in(EquipmentSlot::OffhandWeapon),
            Some(second)
        );
        assert!(equipment.equip(&inventory, heavy, &rules).is_err());
        assert!(
            equipment
                .equip_offhand_with_character(&inventory, first, &rules, None)
                .is_err()
        );
        let saved = ron::to_string(&equipment).unwrap();
        assert_eq!(ron::from_str::<Equipment>(&saved).unwrap(), equipment);
        let mut replayed = before;
        apply_item_events_with_rules(&mut inventory, &mut replayed, &rules, &events);
        assert_eq!(replayed, equipment);
        assert_eq!(
            equipment.unequip(second).unwrap(),
            EquipmentSlot::OffhandWeapon
        );
    }

    #[test]
    fn shield_equipment_events_replay_and_round_trip() {
        let shield = id("test.item.shield");
        let mut rules = rules();
        rules
            .insert(
                shield.clone(),
                crate::InventoryItemRules {
                    slot_cost: 1,
                    stack_limit: None,
                    quest_item: false,
                    equipment_slot: Some(EquipmentSlot::Shield),
                    equipment_requirements: Vec::new(),
                    requires_attunement: false,
                    attunement_requirements: Vec::new(),
                    incompatible_equipment_tags: std::collections::BTreeSet::new(),
                },
            )
            .unwrap();
        let mut inventory = Inventory::new(1);
        let instance = inventory
            .add_unique_item(shield, None, ItemQuality::Standard, None, &rules)
            .unwrap();
        let mut equipment = Equipment::default();
        let events = handle_item_command(
            &inventory,
            &equipment,
            &rules,
            &ItemCommand::EquipItem { instance },
        );
        let events: Vec<ItemEvent> = ron::from_str(&ron::to_string(&events).unwrap()).unwrap();
        apply_item_events_with_rules(&mut inventory, &mut equipment, &rules, &events);
        assert_eq!(equipment.equipped_in(EquipmentSlot::Shield), Some(instance));
        assert_eq!(
            ron::from_str::<Equipment>(&ron::to_string(&equipment).unwrap()).unwrap(),
            equipment
        );
        let events = handle_item_command(
            &inventory,
            &equipment,
            &rules,
            &ItemCommand::UnequipItem { instance },
        );
        apply_item_events_with_rules(&mut inventory, &mut equipment, &rules, &events);
        assert_eq!(equipment.equipped_in(EquipmentSlot::Shield), None);
    }

    #[test]
    fn attunement_commands_should_check_rules_and_replay_atomically() {
        let item = id("academy.item.attuned-wand");
        let feature = id("academy.feature.attunement");
        let mut rules = InventoryRules::with_attunement_limit(Some(1))
            .expect("positive attunement limit is valid");
        rules
            .insert(
                item.clone(),
                InventoryItemRules {
                    slot_cost: 1,
                    stack_limit: None,
                    quest_item: false,
                    equipment_slot: Some(EquipmentSlot::Wand),
                    equipment_requirements: Vec::new(),
                    requires_attunement: true,
                    attunement_requirements: vec![RulePredicate::HasFeature(feature.clone())],
                    incompatible_equipment_tags: std::collections::BTreeSet::new(),
                },
            )
            .expect("attuned item rules are valid");
        let mut inventory = Inventory::new(2);
        let instance = inventory
            .add_unique_item(item, None, ItemQuality::Standard, None, &rules)
            .expect("attuned item fits");
        let mut eligible = CharacterAggregate::new(id("ruleset.test"), "fingerprint".to_owned());
        eligible.features.insert(feature);
        let ineligible = CharacterAggregate::new(id("ruleset.test"), "fingerprint".to_owned());
        let equipment = Equipment::default();
        let command = ItemCommand::AttuneItem { instance };
        let events = handle_item_command_with_character(
            &inventory,
            &equipment,
            &rules,
            Some(&eligible),
            &command,
        );

        assert!(matches!(events.as_slice(), [ItemEvent::ItemAttuned { .. }]));

        let mut replayed = Equipment::default();
        apply_item_events_with_character(
            &mut inventory.clone(),
            &mut replayed,
            &rules,
            Some(&ineligible),
            &events,
        );
        assert!(!replayed.attuned_items().contains(&instance));
        apply_item_events_with_character(
            &mut inventory,
            &mut replayed,
            &rules,
            Some(&eligible),
            &events,
        );
        assert!(replayed.attuned_items().contains(&instance));

        let remove_events = handle_item_command(
            &inventory,
            &replayed,
            &rules,
            &ItemCommand::RemoveUniqueItem { instance },
        );
        assert!(matches!(
            remove_events.as_slice(),
            [ItemEvent::ItemCommandRejected { reason }]
                if reason.contains("must be unattuned")
        ));

        let unattune_events = handle_item_command(
            &inventory,
            &replayed,
            &rules,
            &ItemCommand::UnattuneItem { instance },
        );
        assert!(matches!(
            unattune_events.as_slice(),
            [ItemEvent::ItemUnattuned { .. }]
        ));
        apply_item_events_with_rules(&mut inventory, &mut replayed, &rules, &unattune_events);
        assert!(!replayed.attuned_items().contains(&instance));

        let remove_events = handle_item_command(
            &inventory,
            &replayed,
            &rules,
            &ItemCommand::RemoveUniqueItem { instance },
        );
        assert!(matches!(
            remove_events.as_slice(),
            [ItemEvent::UniqueItemRemoved { .. }]
        ));
        apply_item_events_with_rules(&mut inventory, &mut replayed, &rules, &remove_events);
        assert!(!inventory.unique_items().contains_key(&instance));
    }
}
