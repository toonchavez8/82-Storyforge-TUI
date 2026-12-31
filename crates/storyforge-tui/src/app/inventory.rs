//! Inventory presentation, equipment, and item commands.

use super::{
    App, ContentId, EquipmentSlot, FmtWrite, GameCommand, GameEvent, ItemCommand, ItemEvent,
    ItemInstance, ItemInstanceId, ItemQuality, ItemUseEffect,
};

/// Which authoritative inventory model supplied a displayed item.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum InventoryEntrySource {
    /// A creation-time item grant retained on the character aggregate.
    StartingKit,
    /// An item held by the runtime game inventory.
    Carried,
}

/// Display data assembled from character, game, and ruleset state.
#[derive(Debug, Clone)]
pub(crate) struct InventoryEntry {
    pub(crate) definition_id: ContentId,
    pub(crate) title: String,
    pub(crate) description: String,
    pub(crate) source: InventoryEntrySource,
    pub(crate) quantity: u32,
    pub(crate) unique_instance: Option<ItemInstanceId>,
    pub(crate) quality: Option<ItemQuality>,
    pub(crate) use_effect: Option<ItemUseEffect>,
    pub(crate) charges: Option<u16>,
    pub(crate) kind: Option<String>,
    pub(crate) slot_cost: Option<u16>,
    pub(crate) equipment_slot: Option<EquipmentSlot>,
    pub(crate) equipped_slot: Option<EquipmentSlot>,
    pub(crate) offhand_action: Option<ItemInstanceId>,
    pub(crate) requires_attunement: bool,
    pub(crate) attuned: bool,
    pub(crate) quest_item: bool,
    pub(crate) effects: Vec<String>,
    pub(crate) tags: Vec<String>,
}

impl App {
    /// Returns the creation grants and runtime items currently owned by the character.
    #[must_use]
    pub(crate) fn inventory_entries(&self) -> Vec<InventoryEntry> {
        let state = self.engine.state();
        let mut entries = Vec::new();

        if let Some(character) = &state.character {
            for item in &character.inventory {
                if let Some(index) = entries.iter().position(|entry: &InventoryEntry| {
                    entry.source == InventoryEntrySource::StartingKit
                        && entry.definition_id == *item
                }) {
                    entries[index].quantity = entries[index].quantity.saturating_add(1);
                } else {
                    entries.push(self.make_inventory_entry(
                        item,
                        InventoryEntrySource::StartingKit,
                        1,
                        None,
                    ));
                }
            }
        }

        for (item, quantity) in state.inventory.stacks() {
            entries.push(self.make_inventory_entry(
                item,
                InventoryEntrySource::Carried,
                *quantity,
                None,
            ));
        }
        for instance in state.inventory.unique_items().values() {
            entries.push(self.make_inventory_entry(
                &instance.definition_id,
                InventoryEntrySource::Carried,
                1,
                Some(instance),
            ));
        }
        entries
    }

    /// Returns the loaded runtime inventory's used and maximum slot count.
    #[must_use]
    pub(crate) fn inventory_usage(&self) -> Option<(u64, u16)> {
        let campaign = self.campaign.as_ref()?;
        let rules = campaign.ruleset.inventory_rules().ok()?;
        let inventory = &self.engine.state().inventory;
        Some((
            inventory.used_slots(&rules).ok()?,
            inventory.capacity_slots(),
        ))
    }

    pub(in crate::app) fn make_inventory_entry(
        &self,
        definition_id: &ContentId,
        source: InventoryEntrySource,
        quantity: u32,
        instance: Option<&ItemInstance>,
    ) -> InventoryEntry {
        let state = self.engine.state();
        let definition = self.campaign.as_ref().and_then(|campaign| {
            campaign
                .ruleset
                .catalog
                .items
                .iter()
                .find(|item| &item.id == definition_id)
        });
        let profile = definition.and_then(|item| item.inventory.as_ref());
        let equipped_slot = instance.and_then(|instance| {
            [
                EquipmentSlot::Wand,
                EquipmentSlot::Robe,
                EquipmentSlot::AccessoryOne,
                EquipmentSlot::AccessoryTwo,
                EquipmentSlot::Utility,
                EquipmentSlot::FamiliarGear,
                EquipmentSlot::Weapon,
                EquipmentSlot::OffhandWeapon,
                EquipmentSlot::Shield,
            ]
            .into_iter()
            .find(|slot| state.equipment.equipped_in(*slot) == Some(instance.instance_id))
        });
        let effects = definition.map_or_else(Vec::new, |item| {
            let derived = self
                .campaign
                .as_ref()
                .map(|campaign| campaign.ruleset.catalog.derived.as_slice())
                .unwrap_or_default();
            item.modifiers
                .iter()
                .map(|(target, formulas)| {
                    let title = derived
                        .iter()
                        .find(|value| &value.id == target)
                        .map_or_else(|| target.to_string(), |value| value.title.clone());
                    format!(
                        "{title}: {}",
                        formulas
                            .iter()
                            .map(|formula| format!("{formula:?}"))
                            .collect::<Vec<_>>()
                            .join(", ")
                    )
                })
                .collect()
        });

        InventoryEntry {
            definition_id: definition_id.clone(),
            title: instance
                .and_then(|instance| instance.custom_name.clone())
                .or_else(|| definition.map(|item| item.title.clone()))
                .unwrap_or_else(|| definition_id.to_string()),
            description: definition.map_or_else(
                || "No item description is available in the active ruleset.".to_owned(),
                |item| item.description.clone(),
            ),
            source,
            quantity,
            unique_instance: instance.map(|instance| instance.instance_id),
            quality: instance.map(|instance| instance.quality),
            use_effect: definition
                .zip(instance)
                .and_then(|(definition, instance)| definition.use_effects.get(&instance.quality))
                .cloned(),
            charges: instance.and_then(|instance| instance.charges),
            kind: definition.map(|item| format!("{:?}", item.kind)),
            slot_cost: profile.map(|profile| profile.slot_cost),
            equipment_slot: profile.and_then(|profile| profile.equipment_slot),
            equipped_slot,
            offhand_action: instance
                .filter(|_| {
                    equipped_slot.is_none()
                        && definition
                            .and_then(|item| item.weapon_profile.as_ref())
                            .is_some_and(|weapon| {
                                weapon.light && weapon.normal_range_feet.is_none()
                            })
                })
                .map(|instance| instance.instance_id),
            requires_attunement: profile.is_some_and(|profile| profile.requires_attunement),
            attuned: instance.is_some_and(|instance| {
                state
                    .equipment
                    .attuned_items()
                    .contains(&instance.instance_id)
            }),
            quest_item: profile.is_some_and(|profile| profile.quest_item)
                || state.inventory.quest_items().contains(definition_id),
            effects,
            tags: definition.map_or_else(Vec::new, |item| {
                item.tags.iter().map(ToString::to_string).collect()
            }),
        }
    }

    pub(in crate::app) fn activate_inventory_selection(&mut self) {
        let Some(entry) = self
            .inventory_entries()
            .get(self.inventory_selected)
            .cloned()
        else {
            return;
        };
        if entry.source == InventoryEntrySource::StartingKit && entry.equipment_slot.is_some() {
            let instance = ItemInstanceId(self.engine.state().inventory.next_instance_id());
            self.dispatch_inventory_command(
                ItemCommand::ClaimStartingItem {
                    item: entry.definition_id,
                },
                "Starting item moved into inventory.",
            );
            if self
                .engine
                .state()
                .inventory
                .unique_items()
                .contains_key(&instance)
            {
                self.inventory_selected = self
                    .inventory_entries()
                    .iter()
                    .position(|entry| entry.unique_instance == Some(instance))
                    .unwrap_or(self.inventory_selected);
                self.dispatch_inventory_command(
                    ItemCommand::EquipItem { instance },
                    "Item equipped.",
                );
            }
            return;
        }
        let Some(instance) = entry.unique_instance else {
            self.creation_message = Some(match entry.source {
                InventoryEntrySource::StartingKit => {
                    "Starting-kit grants are shown from character data; this entry is not a runtime instance.".to_owned()
                }
                InventoryEntrySource::Carried => {
                    "This stack has no direct inventory action.".to_owned()
                }
            });
            return;
        };

        let state = self.engine.state();
        let (command, message) = if state.equipment.contains_instance(instance) {
            (ItemCommand::UnequipItem { instance }, "Item unequipped.")
        } else if entry.requires_attunement && !entry.attuned {
            (
                ItemCommand::AttuneItem { instance },
                "Item attuned. Select it again to equip it.",
            )
        } else if entry.use_effect.is_some() {
            (ItemCommand::UseItem { instance }, "Item consumed.")
        } else if entry.equipment_slot.is_some() {
            (ItemCommand::EquipItem { instance }, "Item equipped.")
        } else {
            self.creation_message =
                Some("This item has no configured equipment action.".to_owned());
            return;
        };
        self.dispatch_inventory_command(command, message);
    }

    pub(in crate::app) fn unattune_inventory_selection(&mut self) {
        let Some(entry) = self
            .inventory_entries()
            .get(self.inventory_selected)
            .cloned()
        else {
            return;
        };
        let Some(instance) = entry.unique_instance else {
            self.creation_message = Some("Select a runtime item instance first.".to_owned());
            return;
        };
        if !entry.attuned {
            self.creation_message = Some("This item is not attuned.".to_owned());
            return;
        }
        self.dispatch_inventory_command(
            ItemCommand::UnattuneItem { instance },
            "Item is no longer attuned.",
        );
    }

    pub(in crate::app) fn equip_inventory_offhand(&mut self) {
        let entry = self
            .inventory_entries()
            .get(self.inventory_selected)
            .cloned();
        let Some(instance) = entry.and_then(|entry| entry.offhand_action) else {
            self.creation_message =
                Some("Select an unequipped light melee weapon first.".to_owned());
            return;
        };
        self.dispatch_inventory_command(
            ItemCommand::EquipOffhandWeapon { instance },
            "Weapon equipped in the off hand.",
        );
    }

    pub(in crate::app) fn stage_magic_item_identification(&mut self) {
        let instance = self
            .inventory_entries()
            .get(self.inventory_selected)
            .and_then(|entry| entry.unique_instance);
        let Some(instance) =
            instance.filter(|id| self.engine.magic_item_identification_profile(*id).is_some())
        else {
            self.creation_message =
                Some("Select a consumable with an identification profile.".to_owned());
            return;
        };
        if self
            .engine
            .state()
            .identified_magic_items
            .contains(&instance)
        {
            self.creation_message = Some("This item is already identified.".to_owned());
            return;
        }
        self.identification_pending = Some(instance);
        self.identification_slot = 1;
        self.creation_message = None;
    }

    pub(in crate::app) fn confirm_magic_item_identification(&mut self, item: ItemInstanceId) {
        if let Err(reason) = self
            .engine
            .magic_item_identification_preview(item, self.identification_slot)
        {
            self.creation_message = Some(reason);
            return;
        }
        let events = self
            .engine
            .dispatch_interactive(GameCommand::IdentifyMagicItem {
                item,
                slot_level: self.identification_slot,
            });
        if matches!(events.first(), Some(GameEvent::MagicItemIdentified { .. })) {
            self.identification_pending = None;
            self.record_game_rolls(&events);
            self.sync_character_from_engine();
            self.creation_message = Some(match self.persist_save() {
                Ok(()) => "Item identified.".to_owned(),
                Err(error) => format!("Item identified, but saving failed: {error}"),
            });
        } else {
            self.creation_message = Some("Identification was rejected.".to_owned());
        }
    }

    pub(in crate::app) fn dispatch_inventory_command(
        &mut self,
        command: ItemCommand,
        success: &str,
    ) {
        let events = self
            .engine
            .dispatch_interactive(GameCommand::Item(Box::new(command)));
        let rejection = events.iter().find_map(|event| match event {
            GameEvent::CommandRejected { reason } => Some(reason.clone()),
            GameEvent::Item(item_event) => match item_event.as_ref() {
                ItemEvent::ItemCommandRejected { reason } => Some(reason.clone()),
                _ => None,
            },
            _ => None,
        });
        if let Some(reason) = rejection {
            self.creation_message = Some(reason);
            return;
        }
        let usage_message = events.iter().find_map(|event| {
            if let GameEvent::Item(item) = event
                && let ItemEvent::ItemTimedConditionApplied(resolution) = item.as_ref()
            {
                if resolution.no_effect {
                    return Some(format!("Used {}. It had no effect.", resolution.title));
                }
                let mut message = format!(
                    "Used {}. {} lasts {} rounds.",
                    resolution.title,
                    resolution.condition_title,
                    resolution.applied.rounds_remaining
                );
                if !resolution.removed.is_empty() {
                    let _ = write!(message, " Removed {} conditions.", resolution.removed.len());
                }
                return Some(message);
            }
            if let GameEvent::Item(item) = event
                && let ItemEvent::ItemConditionRemoved(resolution) = item.as_ref()
            {
                return Some(format!(
                    "Used {} to remove the magical condition.",
                    resolution.title
                ));
            }
            if let GameEvent::Item(item) = event
                && let ItemEvent::ItemStabilized(resolution) = item.as_ref()
            {
                return Some(format!(
                    "Used {} to stabilize the creature. {} doses remain.",
                    resolution.title, resolution.remaining_charges
                ));
            }
            if let GameEvent::Item(item) = event
                && let ItemEvent::ItemUsed(resolution) = item.as_ref()
            {
                let hp = resolution.current_hp - resolution.previous_hp.max(0);
                let mut message = format!("Used {} and restored {hp} HP.", resolution.title);
                if let Some(status) = &resolution.scene_status
                    && self
                        .engine
                        .state()
                        .scene_conditions
                        .contains_key(&status.id)
                {
                    message.push(' ');
                    message.push_str(&status.title);
                    message.push_str(" until the scene changes.");
                }
                Some(message)
            } else {
                None
            }
        });
        if usage_message.is_some() {
            self.inventory_selected = self
                .inventory_selected
                .min(self.inventory_entries().len().saturating_sub(1));
        }
        self.record_game_rolls(&events);
        self.sync_character_from_engine();
        self.creation_message = match self.persist_save() {
            Ok(()) => Some(usage_message.unwrap_or_else(|| success.to_owned())),
            Err(error) => Some(error.to_string()),
        };
    }
}
