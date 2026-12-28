//! Errors from inventory and equipment operations.

use super::{ContentId, ItemInstanceId};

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
    /// The restored item instance is already present in inventory.
    #[error("item instance {0:?} is already owned")]
    InstanceAlreadyOwned(ItemInstanceId),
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
