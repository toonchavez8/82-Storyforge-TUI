//! Inventory rendering and presentation.

use super::{App, ContentId, InventoryEntrySource, ShopMode, wallet_amount};

pub(super) fn shop_list_text(app: &App) -> String {
    let state = app.engine.state();
    let mut lines = vec![
        String::new(),
        format!("Wallet: {}", state.money.minor_units()),
    ];
    let Some(world) = state.world.as_ref() else {
        lines.push("World location is unavailable.".to_owned());
        return lines.join("\n");
    };
    lines.push(format!(
        "Location: {}",
        app.location_title(&world.current_location)
    ));
    if world.journey.is_some() {
        lines.push("Trading is unavailable during travel.".to_owned());
        return lines.join("\n");
    }
    let current_location = world.current_location.clone();
    lines.push(
        match app.shop_mode {
            ShopMode::Buy => "Mode: Buy",
            ShopMode::Sell => "Mode: Sell",
        }
        .to_owned(),
    );
    lines.push(String::new());
    lines.extend(closed_shop_lines(app, world));
    let entries = app.shop_entries();
    for (index, entry) in entries.iter().enumerate() {
        let marker = if index == app.shop_selected { ">" } else { " " };
        match app.shop_mode {
            ShopMode::Buy => lines.push(format!(
                "{marker} {} (stock: {})",
                entry.item_title, entry.stock
            )),
            ShopMode::Sell => lines.push(format!(
                "{marker} {} × {}",
                entry.item_title, entry.owned_quantity
            )),
        }
    }
    if entries.is_empty() {
        let has_shop_here = app.campaign.as_ref().is_some_and(|campaign| {
            campaign.shops.shops.iter().any(|shop| {
                shop.location == current_location
                    && state
                        .shops
                        .get(&shop.id)
                        .is_some_and(|shop| shop.is_open(world.clock))
            })
        });
        if has_shop_here {
            lines.push(match app.shop_mode {
                ShopMode::Buy => "This shop has no products to sell.".to_owned(),
                ShopMode::Sell => "No eligible owned items have a buyback offer.".to_owned(),
            });
        } else if !app.campaign.as_ref().is_some_and(|campaign| {
            campaign
                .shops
                .shops
                .iter()
                .any(|shop| shop.location == current_location)
        }) {
            lines.push("No runtime shop is authored at this location.".to_owned());
        }
    }
    lines.join("\n")
}

pub(super) fn closed_shop_lines(app: &App, world: &storyforge_core::WorldState) -> Vec<String> {
    let state = app.engine.state();
    let mut lines = Vec::new();
    for shop in app
        .campaign
        .iter()
        .flat_map(|campaign| &campaign.shops.shops)
        .filter(|shop| shop.location == world.current_location)
    {
        if let Some(runtime) = state.shops.get(&shop.id)
            && !runtime.is_open(world.clock)
        {
            lines.push(format!("{} is closed.", shop.title));
            for window in runtime.opening_hours() {
                let days = window
                    .weekdays
                    .iter()
                    .map(|day| format!("{day:?}"))
                    .collect::<Vec<_>>()
                    .join(", ");
                lines.push(format!(
                    "{days} {:02}:{:02}–{:02}:{:02}",
                    window.opens / 60,
                    window.opens % 60,
                    window.closes / 60,
                    window.closes % 60
                ));
            }
            if let Some(next) = runtime.next_open(world.clock) {
                lines.push(format!("Next opening: {}", next.display()));
            }
            lines.push("[x] Preview a wait for opening.".into());
        }
    }
    lines
}

pub(super) fn shop_entry_details(app: &App) -> String {
    let Some(entry) = app.shop_entries().get(app.shop_selected).cloned() else {
        return match app.shop_mode {
            ShopMode::Buy => "\nChoose a shop product to inspect its price and stock.".to_owned(),
            ShopMode::Sell => {
                "\nChoose an accepted carried item to inspect its buyback quote.".to_owned()
            }
        };
    };
    let mut lines = vec![
        String::new(),
        format!("{} — {}", entry.shop_title, entry.item_title),
        format!("Definition: {}", entry.item_id),
        String::new(),
        entry.description.clone(),
        String::new(),
    ];
    match app.shop_mode {
        ShopMode::Buy => {
            lines.push(format!("Stock: {}", entry.stock));
            lines.push(format!("Already owned: {}", entry.owned_quantity));
        }
        ShopMode::Sell => {
            lines.push(format!("Owned: {}", entry.owned_quantity));
            if let Some(instance) = entry.unique_instance {
                lines.push(format!("Instance: #{}", instance.0));
            }
            lines.push(format!("Shop stock after sale: {}", entry.stock));
        }
    }
    lines.push(format!(
        "Quantity: {}",
        app.shop_quantity.min(entry.max_quantity).max(1)
    ));
    if let Some(price) = entry.unit_price {
        lines.push(format!("Unit price: {}", price.minor_units()));
    } else if let Some(error) = &entry.price_error {
        lines.push(format!("Price unavailable: {error}"));
    }
    match app.shop_quote_total(&entry) {
        Ok(total) => {
            lines.push(format!("Current total: {}", total.minor_units()));
            if app.shop_mode == ShopMode::Buy && total > app.engine.state().money {
                lines.push("Blocked: wallet balance is too low".to_owned());
            }
        }
        Err(error) => lines.push(format!("Current quote unavailable: {error}")),
    }
    lines.push(format!(
        "Modifiers (basis points): markup {}, scarcity {}, faction {}, relationship {}, difficulty {}; minimum {}",
        entry.modifiers.shop_markup,
        entry.modifiers.scarcity,
        entry.modifiers.faction,
        entry.modifiers.relationship,
        entry.modifiers.difficulty,
        entry.modifiers.minimum_legal_price.minor_units()
    ));
    if let Some(reason) = entry.blocked_reason {
        lines.push(format!("Unavailable: {reason}"));
    }
    if let Some(message) = &app.creation_message {
        lines.push(String::new());
        lines.push(message.clone());
    }
    lines.join("\n")
}

pub(super) fn inventory_list_text(app: &App, entries: &[crate::app::InventoryEntry]) -> String {
    let state = app.engine.state();
    let mut lines = vec![
        String::new(),
        format!("Wallet: {}", wallet_amount(state.money)),
    ];
    if state.inventory.stacks().is_empty() && state.inventory.unique_items().is_empty() {
        lines.push("Runtime inventory: empty".to_owned());
    } else if let Some((used, capacity)) = app.inventory_usage() {
        lines.push(format!("Runtime capacity: {used}/{capacity} units"));
    }
    let rules = app.engine.inventory_rules();
    if let (Ok(Some(weight)), Some(limit)) = (
        state.inventory.weight_half_pounds(rules),
        rules.carrying_limit_half_pounds(),
    ) {
        lines.push(format!(
            "Carried weight: {} / {}",
            format_half_pounds(weight),
            format_half_pounds(u64::from(limit)),
        ));
    }
    lines.push(String::new());
    for (index, entry) in entries.iter().enumerate() {
        let marker = if index == app.inventory_selected {
            ">"
        } else {
            " "
        };
        let source = match entry.source {
            InventoryEntrySource::StartingKit => "starting",
            InventoryEntrySource::Carried => "carried",
        };
        lines.push(format!(
            "{marker} {} × {} ({source})",
            entry.quantity, entry.title
        ));
    }
    if entries.is_empty() {
        lines.push("No starting or carried items.".to_owned());
    }
    lines.extend([
        String::new(),
        "Prices appear in runtime shops.".to_owned(),
        "[Up/Down] Select  [Esc] Return".to_owned(),
    ]);
    lines.join("\n")
}

pub(super) fn format_half_pounds(value: u64) -> String {
    if value.is_multiple_of(2) {
        format!("{} lb", value / 2)
    } else {
        format!("{}.5 lb", value / 2)
    }
}

pub(super) fn magic_item_identification_notice(
    app: &App,
    entry: &crate::app::InventoryEntry,
) -> Option<String> {
    let instance = entry.unique_instance?;
    let profile = app.engine.magic_item_identification_profile(instance)?;
    if app.identification_pending == Some(instance) {
        let status = app
            .engine
            .magic_item_identification_preview(instance, app.identification_slot)
            .map_or_else(
                |reason| reason,
                |()| "Enter to cast and identify this item.".to_owned(),
            );
        return Some(format!(
            "\n{}\nIdentify with {}\nSpell slot: {}\n\n{}",
            entry.title, profile.spell, app.identification_slot, status
        ));
    }
    if app
        .engine
        .state()
        .identified_magic_items
        .contains(&instance)
    {
        return None;
    }
    let mut text = format!(
        "\n{}\nUnidentified magic consumable\n\n[Y] Identify with a spell",
        entry.title
    );
    if let Some(message) = &app.creation_message {
        text.push_str("\n\n");
        text.push_str(message);
    }
    Some(text)
}

pub(super) fn append_identified_magic_item_details(
    app: &App,
    entry: &crate::app::InventoryEntry,
    lines: &mut Vec<String>,
) {
    let Some(profile) = entry
        .unique_instance
        .and_then(|id| app.engine.magic_item_identification_profile(id))
    else {
        return;
    };
    lines.push("Identified properties:".to_owned());
    lines.extend(
        profile
            .properties
            .iter()
            .map(|property| format!("  {property}")),
    );
    lines.push(format!("Usage: {}", profile.usage));
    let spell_title = |id: &ContentId| {
        app.campaign
            .as_ref()
            .and_then(|campaign| {
                campaign
                    .ruleset
                    .catalog
                    .spells
                    .iter()
                    .find(|spell| &spell.id == id)
            })
            .map_or_else(|| id.to_string(), |spell| spell.title.clone())
    };
    if let Some(spell) = &profile.created_by {
        lines.push(format!("Created by: {}", spell_title(spell)));
    }
    if !profile.affecting_spells.is_empty() {
        lines.push(format!(
            "Affecting spells: {}",
            profile
                .affecting_spells
                .iter()
                .map(spell_title)
                .collect::<Vec<_>>()
                .join(", ")
        ));
    }
}

pub(super) fn inventory_entry_details(
    app: &App,
    entry: Option<&crate::app::InventoryEntry>,
) -> String {
    let Some(entry) = entry else {
        return "\nChoose a starting-kit or carried item to inspect it.".to_owned();
    };
    if let Some(notice) = magic_item_identification_notice(app, entry) {
        return notice;
    }
    let source = match entry.source {
        InventoryEntrySource::StartingKit => "Starting kit (character creation)",
        InventoryEntrySource::Carried => "Runtime inventory",
    };
    let kind = entry.kind.as_deref().unwrap_or("Unclassified");
    let mut lines = vec![
        String::new(),
        format!("{} × {}", entry.quantity, entry.title),
        format!("Source: {source}"),
        format!("Kind: {kind}"),
        format!("Definition: {}", entry.definition_id),
        String::new(),
        entry.description.clone(),
    ];
    if let Some(slot_cost) = entry.slot_cost {
        lines.push(format!("Capacity cost: {slot_cost} per item"));
    } else {
        lines.push("Runtime item profile: not configured".to_owned());
    }
    if let Some(instance) = entry.unique_instance {
        lines.push(format!("Instance: #{}", instance.0));
    }
    if let Some(quality) = entry.quality {
        lines.push(format!("Quality: {quality:?}"));
    }
    if let Some(charges) = entry.charges {
        lines.push(format!("Charges: {charges}"));
    }
    if entry.quest_item {
        lines.push("Quest item: protected".to_owned());
    }
    if let Some(slot) = entry.equipped_slot {
        lines.push(format!("Equipped: {}", equipment_slot_title(slot)));
    } else if let Some(slot) = entry.equipment_slot {
        lines.push(format!("Equipment slot: {}", equipment_slot_title(slot)));
    }
    if entry.requires_attunement {
        lines.push(if entry.attuned {
            "Attunement: attuned".to_owned()
        } else {
            "Attunement: required".to_owned()
        });
    }
    append_identified_magic_item_details(app, entry, &mut lines);
    lines.extend(
        entry
            .effects
            .iter()
            .map(|effect| format!("Effect: {effect}")),
    );
    if !entry.tags.is_empty() {
        lines.push(format!("Tags: {}", entry.tags.join(", ")));
    }
    lines.push(String::new());
    append_inventory_item_actions(entry, &mut lines);
    if let Some(message) = &app.creation_message {
        lines.push(String::new());
        lines.push(message.clone());
    }
    lines.push(String::new());
    lines.push("[Esc] Return".to_owned());
    lines.join("\n")
}

pub(super) fn append_inventory_item_actions(
    entry: &crate::app::InventoryEntry,
    lines: &mut Vec<String>,
) {
    if entry.unique_instance.is_some() {
        if let Some(effect) = &entry.use_effect {
            if let Some(timed) = &effect.timed_condition {
                lines.push(format!("Applies a condition for {} rounds", timed.rounds));
                if !timed.removes_condition_tags.is_empty() {
                    lines.push("Removes matching conditions from you".to_owned());
                }
                lines.push("[Enter] Use one dose".to_owned());
                return;
            }
            if effect.stabilizes_downed_creature {
                lines.push("Stabilizes a downed living opponent within 5 feet".to_owned());
                lines.push("[Enter] Use one dose".to_owned());
                return;
            }
            if effect.removes_magical_condition.is_some() {
                lines.push("Removes the configured spell condition within 5 feet".to_owned());
                lines.push("[Enter] Use one dose".to_owned());
                return;
            }
            let dice = effect
                .healing
                .iter()
                .map(|group| format!("{}d{}", group.count, group.sides))
                .collect::<Vec<_>>()
                .join(" + ");
            let modifier = match effect.modifier.cmp(&0) {
                std::cmp::Ordering::Greater => format!(" + {}", effect.modifier),
                std::cmp::Ordering::Less => format!(" - {}", effect.modifier.unsigned_abs()),
                std::cmp::Ordering::Equal => String::new(),
            };
            lines.push(format!("Heals {dice}{modifier} HP"));
            if let Some(status) = &effect.scene_status {
                lines.push(format!("{} until the scene changes", status.title));
            }
            lines.push("[Enter] Use one dose".to_owned());
        } else if entry.equipped_slot.is_some() {
            lines.push("[Enter] Unequip".to_owned());
        } else if entry.requires_attunement && !entry.attuned {
            lines.push("[Enter] Attune, then Enter to equip".to_owned());
        } else if entry.equipment_slot.is_some() {
            lines.push("[Enter] Equip".to_owned());
        }
        if entry.offhand_action.is_some() && (!entry.requires_attunement || entry.attuned) {
            lines.push("[B] Equip in off hand".to_owned());
        }
        if entry.attuned {
            lines.push("[x] End attunement".to_owned());
        }
    } else if entry.source == InventoryEntrySource::StartingKit {
        lines.push(
            "This creation grant is view-only until runtime item rules are configured.".to_owned(),
        );
    } else {
        lines.push("No direct action is configured for this stack.".to_owned());
    }
}

pub(super) fn equipment_slot_title(slot: storyforge_core::EquipmentSlot) -> &'static str {
    match slot {
        storyforge_core::EquipmentSlot::Wand => "Wand",
        storyforge_core::EquipmentSlot::Robe => "Robe",
        storyforge_core::EquipmentSlot::AccessoryOne => "Accessory 1",
        storyforge_core::EquipmentSlot::AccessoryTwo => "Accessory 2",
        storyforge_core::EquipmentSlot::Utility => "Utility",
        storyforge_core::EquipmentSlot::FamiliarGear => "Familiar gear",
        storyforge_core::EquipmentSlot::Weapon => "Weapon",
        storyforge_core::EquipmentSlot::OffhandWeapon => "Off hand",
        storyforge_core::EquipmentSlot::Shield => "Shield",
    }
}
