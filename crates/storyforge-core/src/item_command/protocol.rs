//! Serializable command and event types for inventory and equipment changes.
//!
//! These enum variants and fields are replay and save protocol. Keep them
//! stable while changing command validation or event application in the parent
//! module.

use serde::{Deserialize, Serialize};

use crate::{
    ContentId, Equipment, EquipmentSlot, Inventory, ItemInstance, ItemInstanceId, ItemQuality,
    LootEntry, LootSelection, Money, PurchaseQuote, PurchaseReceipt, SaleQuote, SaleReceipt, Shop,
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
