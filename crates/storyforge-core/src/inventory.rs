use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use crate::{ContentId, RulePredicate};

mod equipment;
mod errors;
mod rules;
mod storage;

pub use errors::InventoryError;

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
