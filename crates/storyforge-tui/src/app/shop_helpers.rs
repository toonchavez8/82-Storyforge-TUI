//! Shop quotes and transactions used by the terminal.

use super::{GameState, InventoryEntry, InventoryEntrySource, LoadedCampaign, ShopEntry, ShopMode};

pub(super) fn shop_entries_for_definition(
    state: &GameState,
    campaign: &LoadedCampaign,
    definition: &storyforge_content::ShopDefinition,
    mode: ShopMode,
    owned_entries: &[InventoryEntry],
) -> Vec<ShopEntry> {
    let Some(runtime_shop) = state.shops.get(&definition.id) else {
        return Vec::new();
    };
    definition
        .products
        .iter()
        .flat_map(|product| {
            let stock = runtime_shop.stock(&product.item).unwrap_or_default();
            match mode {
                ShopMode::Buy
                    if product.required_option.as_ref().is_some_and(|required| {
                        !state
                            .character
                            .as_ref()
                            .is_some_and(|character| character.has_option(required))
                    }) =>
                {
                    Vec::new()
                }
                ShopMode::Buy => vec![buy_shop_entry(state, campaign, definition, product, stock)],
                ShopMode::Sell => sell_shop_entries(definition, product, stock, owned_entries),
            }
        })
        .collect()
}

pub(super) fn buy_shop_entry(
    state: &GameState,
    campaign: &LoadedCampaign,
    definition: &storyforge_content::ShopDefinition,
    product: &storyforge_content::ShopProductDefinition,
    stock: u32,
) -> ShopEntry {
    let item = campaign
        .ruleset
        .catalog
        .items
        .iter()
        .find(|item| item.id == product.item);
    let item_title = item.map_or_else(|| product.item.to_string(), |item| item.title.clone());
    let description = item.map_or_else(String::new, |item| item.description.clone());
    let (unit_price, price_error) = match product.modifiers.apply(product.base_unit_price) {
        Ok(price) => (Some(price), None),
        Err(error) => (None, Some(error.to_string())),
    };
    let stack_quantity = state
        .inventory
        .stacks()
        .get(&product.item)
        .copied()
        .unwrap_or_default();
    let unique_quantity = state
        .inventory
        .unique_items()
        .values()
        .filter(|instance| instance.definition_id == product.item)
        .count();
    let owned_quantity =
        stack_quantity.saturating_add(u32::try_from(unique_quantity).unwrap_or(u32::MAX));

    ShopEntry {
        shop_id: definition.id.clone(),
        shop_title: definition.title.clone(),
        item_id: product.item.clone(),
        item_title,
        description,
        stock,
        owned_quantity,
        max_quantity: stock,
        unique_instance: None,
        unit_price,
        modifiers: product.modifiers,
        price_error,
        blocked_reason: (stock == 0).then(|| "Out of stock".to_owned()),
    }
}

pub(super) fn sell_shop_entries(
    definition: &storyforge_content::ShopDefinition,
    product: &storyforge_content::ShopProductDefinition,
    stock: u32,
    owned_entries: &[InventoryEntry],
) -> Vec<ShopEntry> {
    let Some(buyback) = product.buyback else {
        return Vec::new();
    };
    let (unit_price, price_error) = match buyback.modifiers.apply(buyback.base_unit_price) {
        Ok(price) => (Some(price), None),
        Err(error) => (None, Some(error.to_string())),
    };
    owned_entries
        .iter()
        .filter(|entry| {
            entry.source == InventoryEntrySource::Carried && entry.definition_id == product.item
        })
        .map(|owned| {
            let blocked_reason = if owned.quest_item {
                Some("Quest items cannot be sold".to_owned())
            } else if owned.equipped_slot.is_some() {
                Some("Unequip this item before selling it".to_owned())
            } else if owned.attuned {
                Some("End attunement before selling this item".to_owned())
            } else {
                None
            };
            ShopEntry {
                shop_id: definition.id.clone(),
                shop_title: definition.title.clone(),
                item_id: product.item.clone(),
                item_title: owned.title.clone(),
                description: owned.description.clone(),
                stock,
                owned_quantity: owned.quantity,
                max_quantity: if owned.unique_instance.is_some() {
                    1
                } else {
                    owned.quantity
                },
                unique_instance: owned.unique_instance,
                unit_price,
                modifiers: buyback.modifiers,
                price_error: price_error.clone(),
                blocked_reason,
            }
        })
        .collect()
}
