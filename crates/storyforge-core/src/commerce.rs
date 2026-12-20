use std::collections::BTreeMap;

use crate::{
    ContentId, EconomyError, Equipment, GameState, Inventory, InventoryError, InventoryRules,
    ItemEvent, ItemQuality, Money, PurchaseQuote, PurchaseReceipt, SaleQuote, SaleReceipt, Shop,
};

/// Checks the character's source choices before a purchase or its replay.
pub(crate) fn purchase_access_rejection(
    state: &GameState,
    quote: &PurchaseQuote,
) -> Option<String> {
    let required = state
        .shops
        .get(quote.shop())?
        .purchase_requirement(quote.item())?;
    if state
        .character
        .as_ref()
        .is_some_and(|character| character.has_option(required))
    {
        None
    } else {
        Some(format!("purchase requires character choice `{required}`"))
    }
}

/// Produces one replayable, atomic purchase event from the current game state.
pub(crate) fn handle_buy_item(
    inventory: &Inventory,
    balance: Money,
    shops: &BTreeMap<ContentId, Shop>,
    rules: &InventoryRules,
    quote: &PurchaseQuote,
) -> ItemEvent {
    let Some(shop) = shops.get(quote.shop()) else {
        return rejected(format!("shop `{}` is not available", quote.shop()));
    };
    if shop.id() != quote.shop() {
        return rejected(format!("shop `{}` has mismatched state", quote.shop()));
    }

    let previous_inventory = inventory.clone();
    let previous_shop = shop.clone();
    let mut current_inventory = inventory.clone();
    let mut current_shop = shop.clone();
    let mut current_balance = balance;
    match complete_purchase(
        &mut current_shop,
        &mut current_inventory,
        &mut current_balance,
        rules,
        quote,
    ) {
        Ok(receipt) => ItemEvent::ItemPurchased {
            quote: quote.clone(),
            receipt,
            previous_inventory: Box::new(previous_inventory),
            current_inventory: Box::new(current_inventory),
            previous_shop: Box::new(previous_shop),
            current_shop: Box::new(current_shop),
        },
        Err(error) => rejected(error.to_string()),
    }
}

/// Rechecks a purchase event against current state before applying any part of it.
pub(crate) fn apply_purchase_event(
    state: &mut GameState,
    rules: &InventoryRules,
    event: &ItemEvent,
) {
    let ItemEvent::ItemPurchased {
        quote,
        receipt,
        previous_inventory,
        current_inventory,
        previous_shop,
        current_shop,
    } = event
    else {
        return;
    };

    if purchase_access_rejection(state, quote).is_some() {
        return;
    }
    let Some(current_shop_state) = state.shops.get(quote.shop()) else {
        return;
    };
    if state.inventory != **previous_inventory
        || current_shop_state != previous_shop.as_ref()
        || state.money != receipt.balance_before
        || previous_shop.id() != quote.shop()
        || current_shop.id() != quote.shop()
    {
        return;
    }

    let mut replayed_shop = current_shop_state.clone();
    let mut replayed_inventory = state.inventory.clone();
    let mut replayed_balance = state.money;
    if complete_purchase(
        &mut replayed_shop,
        &mut replayed_inventory,
        &mut replayed_balance,
        rules,
        quote,
    )
    .is_ok_and(|replayed_receipt| {
        replayed_receipt == *receipt
            && replayed_inventory == **current_inventory
            && replayed_shop == **current_shop
            && replayed_balance == receipt.balance_after
    }) {
        state.inventory = replayed_inventory;
        state.money = replayed_balance;
        state.shops.insert(quote.shop().clone(), replayed_shop);
    }
}

/// Produces one replayable, atomic sale event from the current game state.
pub(crate) fn handle_sell_item(
    inventory: &Inventory,
    equipment: &Equipment,
    balance: Money,
    shops: &BTreeMap<ContentId, Shop>,
    rules: &InventoryRules,
    quote: &SaleQuote,
    instance: Option<crate::ItemInstanceId>,
) -> ItemEvent {
    let Some(shop) = shops.get(quote.shop()) else {
        return rejected(format!("shop `{}` is not available", quote.shop()));
    };
    if shop.id() != quote.shop() {
        return rejected(format!("shop `{}` has mismatched state", quote.shop()));
    }

    let previous_inventory = inventory.clone();
    let previous_shop = shop.clone();
    let mut current_inventory = inventory.clone();
    let mut current_shop = shop.clone();
    let mut current_balance = balance;
    match complete_sale(
        &mut current_shop,
        &mut current_inventory,
        equipment,
        &mut current_balance,
        rules,
        quote,
        instance,
    ) {
        Ok(receipt) => ItemEvent::ItemSold {
            quote: quote.clone(),
            instance,
            receipt,
            previous_inventory: Box::new(previous_inventory),
            current_inventory: Box::new(current_inventory),
            previous_shop: Box::new(previous_shop),
            current_shop: Box::new(current_shop),
        },
        Err(error) => rejected(error.to_string()),
    }
}

/// Rechecks a sale event against current state before applying any part of it.
pub(crate) fn apply_sale_event(state: &mut GameState, rules: &InventoryRules, event: &ItemEvent) {
    let ItemEvent::ItemSold {
        quote,
        instance,
        receipt,
        previous_inventory,
        current_inventory,
        previous_shop,
        current_shop,
    } = event
    else {
        return;
    };

    let Some(current_shop_state) = state.shops.get(quote.shop()) else {
        return;
    };
    if state.inventory != **previous_inventory
        || current_shop_state != previous_shop.as_ref()
        || state.money != receipt.balance_before
        || previous_shop.id() != quote.shop()
        || current_shop.id() != quote.shop()
    {
        return;
    }

    let mut replayed_shop = current_shop_state.clone();
    let mut replayed_inventory = state.inventory.clone();
    let mut replayed_balance = state.money;
    if complete_sale(
        &mut replayed_shop,
        &mut replayed_inventory,
        &state.equipment,
        &mut replayed_balance,
        rules,
        quote,
        *instance,
    )
    .is_ok_and(|replayed_receipt| {
        replayed_receipt == *receipt
            && replayed_inventory == **current_inventory
            && replayed_shop == **current_shop
            && replayed_balance == receipt.balance_after
    }) {
        state.inventory = replayed_inventory;
        state.money = replayed_balance;
        state.shops.insert(quote.shop().clone(), replayed_shop);
    }
}

/// Simulates the shop, money, and inventory changes before committing them together.
fn complete_purchase(
    shop: &mut Shop,
    inventory: &mut Inventory,
    balance: &mut Money,
    rules: &InventoryRules,
    quote: &PurchaseQuote,
) -> Result<PurchaseReceipt, PurchaseError> {
    let mut next_shop = shop.clone();
    let mut next_inventory = inventory.clone();
    let mut next_balance = *balance;
    let receipt = next_shop.purchase(quote, &mut next_balance)?;
    let item_rules = rules
        .get(quote.item())
        .ok_or_else(|| InventoryError::MissingItemRules(quote.item().clone()))?;
    if item_rules.stack_limit.is_some() {
        next_inventory.add_stack(quote.item().clone(), quote.quantity(), rules)?;
    } else {
        let used_slots = next_inventory.used_slots(rules)?;
        let required = used_slots
            .checked_add(u64::from(quote.quantity()) * u64::from(item_rules.slot_cost))
            .ok_or(InventoryError::CapacityOverflow)?;
        if required > u64::from(next_inventory.capacity_slots()) {
            return Err(InventoryError::CapacityExceeded {
                capacity: next_inventory.capacity_slots(),
                required,
            }
            .into());
        }
        for _ in 0..quote.quantity() {
            next_inventory.add_unique_item(
                quote.item().clone(),
                None,
                ItemQuality::Standard,
                None,
                rules,
            )?;
        }
    }

    *shop = next_shop;
    *inventory = next_inventory;
    *balance = next_balance;
    Ok(receipt)
}

/// Removes the offered inventory and credits proceeds only after all checks pass.
fn complete_sale(
    shop: &mut Shop,
    inventory: &mut Inventory,
    equipment: &Equipment,
    balance: &mut Money,
    rules: &InventoryRules,
    quote: &SaleQuote,
    instance: Option<crate::ItemInstanceId>,
) -> Result<SaleReceipt, SaleError> {
    let mut next_shop = shop.clone();
    let mut next_inventory = inventory.clone();
    let mut next_balance = *balance;
    let item_rules = rules
        .get(quote.item())
        .ok_or_else(|| InventoryError::MissingItemRules(quote.item().clone()))?;

    match instance {
        None if item_rules.stack_limit.is_some() => {
            next_inventory.remove_stack(quote.item(), quote.quantity(), rules)?;
        }
        None => return Err(InventoryError::NotStackable(quote.item().clone()).into()),
        Some(_) if item_rules.stack_limit.is_some() => {
            return Err(InventoryError::NotUnique(quote.item().clone()).into());
        }
        Some(instance_id) => {
            if quote.quantity() != 1 {
                return Err(SaleError::InvalidUniqueQuantity);
            }
            let owned = next_inventory
                .unique_items()
                .get(&instance_id)
                .ok_or(InventoryError::InstanceNotFound(instance_id))?;
            if &owned.definition_id != quote.item() {
                return Err(SaleError::InstanceDoesNotMatchQuote);
            }
            if equipment.contains_instance(instance_id) {
                return Err(InventoryError::ItemEquipped(instance_id).into());
            }
            if equipment.attuned_items().contains(&instance_id) {
                return Err(InventoryError::ItemAttuned(instance_id).into());
            }
            next_inventory.remove_unique_item(instance_id, rules)?;
        }
    }

    let receipt = next_shop.sell(quote, &mut next_balance)?;
    *shop = next_shop;
    *inventory = next_inventory;
    *balance = next_balance;
    Ok(receipt)
}

fn rejected(reason: String) -> ItemEvent {
    ItemEvent::ItemCommandRejected { reason }
}

#[derive(Debug, thiserror::Error)]
enum PurchaseError {
    #[error(transparent)]
    Economy(#[from] EconomyError),
    #[error(transparent)]
    Inventory(#[from] InventoryError),
}

#[derive(Debug, thiserror::Error)]
enum SaleError {
    #[error(transparent)]
    Economy(#[from] EconomyError),
    #[error(transparent)]
    Inventory(#[from] InventoryError),
    #[error("unique items must be sold one instance at a time")]
    InvalidUniqueQuantity,
    #[error("the selected unique item does not match the sale quote")]
    InstanceDoesNotMatchQuote,
}

#[cfg(test)]
mod tests {
    use super::{apply_purchase_event, apply_sale_event, handle_buy_item, handle_sell_item};
    use crate::{
        ContentId, EquipmentSlot, GameCommand, GameEngine, GameEvent, GameState, Inventory,
        InventoryItemRules, InventoryRules, ItemCommand, ItemEvent, ItemQuality, Money,
        PriceModifiers, Shop,
    };

    fn id(value: &str) -> ContentId {
        ContentId::new(value).expect("test IDs are valid")
    }

    fn stack_rules() -> InventoryItemRules {
        InventoryItemRules {
            slot_cost: 1,
            stack_limit: Some(10),
            quest_item: false,
            equipment_slot: None,
            equipment_requirements: Vec::new(),
            requires_attunement: false,
            attunement_requirements: Vec::new(),
            incompatible_equipment_tags: std::collections::BTreeSet::new(),
        }
    }

    fn shop(item: &ContentId, stock: u32) -> Shop {
        let mut shop = Shop::new(id("academy.shop.apothecary"));
        shop.define_product(
            item.clone(),
            stock,
            Money::new(7).expect("price is non-negative"),
            PriceModifiers::default(),
        )
        .expect("product should be valid");
        shop
    }

    fn unique_rules() -> InventoryItemRules {
        InventoryItemRules {
            slot_cost: 1,
            stack_limit: None,
            quest_item: false,
            equipment_slot: Some(EquipmentSlot::Wand),
            equipment_requirements: Vec::new(),
            requires_attunement: false,
            attunement_requirements: Vec::new(),
            incompatible_equipment_tags: std::collections::BTreeSet::new(),
        }
    }

    fn unique_sale_fixture(
        requires_attunement: bool,
    ) -> (
        GameState,
        InventoryRules,
        ContentId,
        ContentId,
        crate::ItemInstanceId,
        crate::SaleQuote,
    ) {
        let scene = id("academy.scene.arrival");
        let item = id("academy.item.wand");
        let shop_id = id("academy.shop.apothecary");
        let mut item_rules = unique_rules();
        item_rules.requires_attunement = requires_attunement;
        let mut rules = InventoryRules::with_attunement_limit(Some(1))
            .expect("positive attunement limit is valid");
        rules
            .insert(item.clone(), item_rules)
            .expect("unique item rules should be valid");

        let mut state = GameState::new(scene);
        state.inventory = Inventory::new(2);
        let instance = state
            .inventory
            .add_unique_item(item.clone(), None, ItemQuality::Standard, None, &rules)
            .expect("unique item should fit");
        let mut shop = shop(&item, 1);
        shop.set_buyback_price(&item, Money::new(9).unwrap(), PriceModifiers::default())
            .unwrap();
        let quote = shop.quote_sell(&item, 1).unwrap();
        state.shops.insert(shop_id.clone(), shop);
        (state, rules, item, shop_id, instance, quote)
    }

    fn fixture() -> (GameState, InventoryRules, crate::PurchaseQuote) {
        let scene = id("academy.scene.arrival");
        let item = id("academy.item.potion");
        let mut rules = InventoryRules::new();
        rules
            .insert(item.clone(), stack_rules())
            .expect("item rules should be valid");
        let mut state = GameState::new(scene);
        state.inventory = Inventory::new(4);
        state.money = Money::new(20).expect("balance is non-negative");
        let shop = shop(&item, 3);
        let quote = shop.quote_buy(&item, 2).expect("stock should suffice");
        state.shops.insert(shop.id().clone(), shop);
        (state, rules, quote)
    }

    #[test]
    fn restricted_purchases_require_the_source_choice_on_command_and_replay() {
        let (mut state, rules, _) = fixture();
        let shop_id = id("academy.shop.apothecary");
        let item = id("academy.item.potion");
        let option = id("ww.background.potioneer");
        let shop = state.shops.get_mut(&shop_id).unwrap();
        shop.set_purchase_requirement(&item, option.clone())
            .unwrap();
        let quote = shop.quote_buy(&item, 1).unwrap();
        let before = state.clone();
        let mut denied = GameEngine::new_with_inventory_rules(state.clone(), 1, rules.clone());
        let rejected = denied.dispatch(GameCommand::Item(Box::new(ItemCommand::BuyItem {
            quote: quote.clone(),
        })));
        assert!(matches!(rejected.as_slice(), [GameEvent::Item(event)]
            if matches!(event.as_ref(), ItemEvent::ItemCommandRejected { reason } if reason.contains("ww.background.potioneer"))));
        assert_eq!(denied.state().money, before.money);
        assert_eq!(denied.state().inventory, before.inventory);
        assert_eq!(denied.state().shops, before.shops);

        let mut character =
            crate::CharacterAggregate::new(id("storyforge.wands-wizards"), "test".to_owned());
        character
            .selections
            .insert(id("ww.category.background"), vec![option]);
        state.character = Some(character);
        let mut allowed = GameEngine::new_with_inventory_rules(state.clone(), 1, rules.clone());
        let events = allowed.dispatch(GameCommand::Item(Box::new(ItemCommand::BuyItem { quote })));
        let [GameEvent::Item(event)] = events.as_slice() else {
            panic!("expected purchase event")
        };
        assert!(matches!(event.as_ref(), ItemEvent::ItemPurchased { .. }));
        let mut replayed = state;
        apply_purchase_event(&mut replayed, &rules, event);
        assert_eq!(replayed.money, allowed.state().money);
        assert_eq!(replayed.inventory, allowed.state().inventory);
        assert_eq!(replayed.shops, allowed.state().shops);
        let mut ineligible = before.clone();
        apply_purchase_event(&mut ineligible, &rules, event);
        assert_eq!(ineligible.money, before.money);
        assert_eq!(ineligible.inventory, before.inventory);
        assert_eq!(ineligible.shops, before.shops);
    }

    #[test]
    fn root_purchase_should_debit_money_add_inventory_and_reduce_stock() {
        let (state, rules, quote) = fixture();
        let mut engine = GameEngine::new_with_inventory_rules(state, 1, rules);
        let events = engine.dispatch(GameCommand::Item(Box::new(ItemCommand::BuyItem { quote })));

        assert!(
            matches!(events.as_slice(), [GameEvent::Item(event)] if matches!(
                event.as_ref(), ItemEvent::ItemPurchased { .. }
            ))
        );
        assert_eq!(engine.state().money, Money::new(6).unwrap());
        assert_eq!(
            engine
                .state()
                .inventory
                .stacks()
                .get(&id("academy.item.potion")),
            Some(&2)
        );
        assert_eq!(
            engine
                .state()
                .shops
                .get(&id("academy.shop.apothecary"))
                .and_then(|shop| shop.stock(&id("academy.item.potion"))),
            Some(1)
        );
    }

    #[test]
    fn shop_transactions_require_the_current_location_and_replay_rechecks_it() {
        let (mut state, rules, quote) = fixture();
        let shop_id = quote.shop().clone();
        let shop_location = id("academy.location.apothecary");
        let other_location = id("academy.location.common-room");
        let locations =
            std::collections::BTreeMap::from([(shop_id.clone(), shop_location.clone())]);

        state.world = Some(crate::WorldState::new(
            other_location.clone(),
            true,
            Vec::new(),
        ));
        let before_rejected_purchase = state.clone();
        let mut away_engine = GameEngine::new_with_inventory_rules(state, 1, rules)
            .with_shop_locations(locations.clone());
        let rejected =
            away_engine.dispatch(GameCommand::Item(Box::new(ItemCommand::BuyItem { quote })));
        assert!(matches!(
            rejected.as_slice(),
            [GameEvent::Item(event)]
                if matches!(event.as_ref(), ItemEvent::ItemCommandRejected { reason }
                    if reason.contains("only available at location"))
        ));
        assert_eq!(
            away_engine.state().inventory,
            before_rejected_purchase.inventory
        );
        assert_eq!(away_engine.state().money, before_rejected_purchase.money);
        assert_eq!(away_engine.state().shops, before_rejected_purchase.shops);
        assert_eq!(away_engine.state().world, before_rejected_purchase.world);

        let (mut state, rules, quote) = fixture();
        state.world = Some(crate::WorldState::new(shop_location, true, Vec::new()));
        let replay_before = state.clone();
        let mut shop_engine = GameEngine::new_with_inventory_rules(state, 1, rules.clone())
            .with_shop_locations(locations.clone());
        let purchase_events =
            shop_engine.dispatch(GameCommand::Item(Box::new(ItemCommand::BuyItem { quote })));
        assert!(matches!(
            purchase_events.as_slice(),
            [GameEvent::Item(event)] if matches!(event.as_ref(), ItemEvent::ItemPurchased { .. })
        ));

        let mut replayed = replay_before;
        replayed.world.as_mut().unwrap().current_location = other_location;
        crate::apply_events_with_crafting_rules_and_shop_locations(
            &mut replayed,
            &purchase_events,
            &rules,
            &crate::LootRules::default(),
            &crate::RulesetCatalog::default(),
            &crate::MagicRules::default(),
            &crate::CraftingRules::default(),
            &locations,
        );
        assert_eq!(replayed.money, Money::new(20).unwrap());
        assert!(replayed.inventory.stacks().is_empty());
        assert_eq!(
            replayed
                .shops
                .get(&shop_id)
                .unwrap()
                .stock(&id("academy.item.potion")),
            Some(3)
        );
    }

    #[test]
    fn root_stack_sale_should_credit_money_and_return_stock_atomically() {
        let (mut state, rules, _) = fixture();
        let item = id("academy.item.potion");
        let shop_id = id("academy.shop.apothecary");
        state.inventory.add_stack(item.clone(), 2, &rules).unwrap();
        state
            .shops
            .get_mut(&shop_id)
            .unwrap()
            .set_buyback_price(&item, Money::new(3).unwrap(), PriceModifiers::default())
            .unwrap();
        let quote = state
            .shops
            .get(&shop_id)
            .unwrap()
            .quote_sell(&item, 1)
            .unwrap();
        let mut engine = GameEngine::new_with_inventory_rules(state, 1, rules);

        let events = engine.dispatch(GameCommand::Item(Box::new(ItemCommand::SellStack {
            quote,
        })));

        assert!(
            matches!(events.as_slice(), [GameEvent::Item(event)] if matches!(
                event.as_ref(), ItemEvent::ItemSold { instance: None, .. }
            ))
        );
        assert_eq!(engine.state().money, Money::new(23).unwrap());
        assert_eq!(engine.state().inventory.stacks().get(&item), Some(&1));
        assert_eq!(
            engine.state().shops.get(&shop_id).unwrap().stock(&item),
            Some(4)
        );
    }

    #[test]
    fn root_unique_item_sale_should_remove_the_quoted_instance() {
        let (state, rules, item, shop_id, instance, quote) = unique_sale_fixture(false);
        let mut engine = GameEngine::new_with_inventory_rules(state, 1, rules);

        let events = engine.dispatch(GameCommand::Item(Box::new(ItemCommand::SellUniqueItem {
            quote,
            instance,
        })));

        assert!(
            matches!(events.as_slice(), [GameEvent::Item(event)] if matches!(
                event.as_ref(), ItemEvent::ItemSold { instance: Some(sold), .. } if *sold == instance
            ))
        );
        assert!(engine.state().inventory.unique_items().is_empty());
        assert_eq!(engine.state().money, Money::new(9).unwrap());
        assert_eq!(
            engine.state().shops.get(&shop_id).unwrap().stock(&item),
            Some(2)
        );
    }

    #[test]
    fn root_stack_sale_should_reject_quest_items_without_mutation() {
        let item = id("academy.item.quest-potion");
        let shop_id = id("academy.shop.apothecary");
        let mut profile = stack_rules();
        profile.quest_item = true;
        let mut rules = InventoryRules::new();
        rules.insert(item.clone(), profile).unwrap();
        let mut state = GameState::new(id("academy.scene.arrival"));
        state.inventory = Inventory::new(4);
        state.inventory.add_stack(item.clone(), 2, &rules).unwrap();
        let mut shop = shop(&item, 1);
        shop.set_buyback_price(&item, Money::new(3).unwrap(), PriceModifiers::default())
            .unwrap();
        let quote = shop.quote_sell(&item, 1).unwrap();
        state.shops.insert(shop_id, shop);
        let before = state.clone();
        let mut engine = GameEngine::new_with_inventory_rules(state, 1, rules);

        let events = engine.dispatch(GameCommand::Item(Box::new(ItemCommand::SellStack {
            quote,
        })));

        assert!(
            matches!(events.as_slice(), [GameEvent::Item(event)] if matches!(
                event.as_ref(), ItemEvent::ItemCommandRejected { .. }
            ))
        );
        assert_eq!(engine.state().inventory, before.inventory);
        assert_eq!(engine.state().money, before.money);
        assert_eq!(engine.state().shops, before.shops);
    }

    #[test]
    fn root_unique_item_sale_should_reject_equipped_items_without_mutation() {
        let (mut state, rules, item, shop_id, instance, quote) = unique_sale_fixture(false);
        state
            .equipment
            .equip(&state.inventory, instance, &rules)
            .expect("owned wand can be equipped");
        let before = state.clone();
        let mut engine = GameEngine::new_with_inventory_rules(state, 1, rules);

        let events = engine.dispatch(GameCommand::Item(Box::new(ItemCommand::SellUniqueItem {
            quote,
            instance,
        })));

        assert!(
            matches!(events.as_slice(), [GameEvent::Item(event)] if matches!(
                event.as_ref(), ItemEvent::ItemCommandRejected { .. }
            ))
        );
        assert_eq!(engine.state().inventory, before.inventory);
        assert_eq!(engine.state().equipment, before.equipment);
        assert_eq!(engine.state().money, before.money);
        assert_eq!(engine.state().shops, before.shops);
        assert!(
            engine
                .state()
                .inventory
                .unique_items()
                .contains_key(&instance)
        );
        assert_eq!(
            engine.state().shops.get(&shop_id).unwrap().stock(&item),
            Some(1)
        );
    }

    #[test]
    fn root_unique_item_sale_should_reject_attuned_items_without_mutation() {
        let (mut state, rules, item, shop_id, instance, quote) = unique_sale_fixture(true);
        state
            .equipment
            .attune(&state.inventory, instance, &rules, None)
            .expect("wand can be attuned");
        let before = state.clone();
        let mut engine = GameEngine::new_with_inventory_rules(state, 1, rules);

        let events = engine.dispatch(GameCommand::Item(Box::new(ItemCommand::SellUniqueItem {
            quote,
            instance,
        })));

        assert!(
            matches!(events.as_slice(), [GameEvent::Item(event)] if matches!(
                event.as_ref(), ItemEvent::ItemCommandRejected { .. }
            ))
        );
        assert_eq!(engine.state().inventory, before.inventory);
        assert_eq!(engine.state().equipment, before.equipment);
        assert_eq!(engine.state().money, before.money);
        assert_eq!(engine.state().shops, before.shops);
        assert!(
            engine
                .state()
                .inventory
                .unique_items()
                .contains_key(&instance)
        );
        assert_eq!(
            engine.state().shops.get(&shop_id).unwrap().stock(&item),
            Some(1)
        );
    }

    #[test]
    fn root_purchase_should_allocate_unique_item_instances_deterministically() {
        let scene = id("academy.scene.arrival");
        let item = id("academy.item.wand");
        let mut rules = InventoryRules::new();
        rules
            .insert(
                item.clone(),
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
            .unwrap();
        let mut state = GameState::new(scene);
        state.inventory = Inventory::new(3);
        state.money = Money::new(20).unwrap();
        let shop = shop(&item, 2);
        let quote = shop.quote_buy(&item, 2).unwrap();
        let shop_id = shop.id().clone();
        state.shops.insert(shop_id, shop);
        let mut engine = GameEngine::new_with_inventory_rules(state, 1, rules);

        let events = engine.dispatch(GameCommand::Item(Box::new(ItemCommand::BuyItem { quote })));

        assert!(
            matches!(events.as_slice(), [GameEvent::Item(event)] if matches!(
                event.as_ref(), ItemEvent::ItemPurchased { .. }
            ))
        );
        assert_eq!(
            engine
                .state()
                .inventory
                .unique_items()
                .keys()
                .copied()
                .collect::<Vec<_>>(),
            vec![crate::ItemInstanceId(1), crate::ItemInstanceId(2)]
        );
        assert_eq!(engine.state().money, Money::new(6).unwrap());
    }

    #[test]
    fn rejected_purchase_should_leave_money_inventory_and_shop_unchanged() {
        let (mut state, rules, quote) = fixture();
        state.inventory = Inventory::new(1);
        let shop_before = state.shops.clone();
        let balance_before = state.money;
        let inventory_before = state.inventory.clone();
        let mut engine = GameEngine::new_with_inventory_rules(state, 1, rules);

        let events = engine.dispatch(GameCommand::Item(Box::new(ItemCommand::BuyItem { quote })));

        assert!(
            matches!(events.as_slice(), [GameEvent::Item(event)] if matches!(
                event.as_ref(), ItemEvent::ItemCommandRejected { .. }
            ))
        );
        assert_eq!(engine.state().money, balance_before);
        assert_eq!(engine.state().inventory, inventory_before);
        assert_eq!(engine.state().shops, shop_before);
    }

    #[test]
    fn stale_quote_and_insufficient_funds_should_reject_without_mutation() {
        let (mut state, rules, quote) = fixture();
        let item = id("academy.item.potion");
        let shop_id = id("academy.shop.apothecary");
        state
            .shops
            .get_mut(&shop_id)
            .unwrap()
            .set_stock(&item, 3)
            .unwrap();
        let before = state.clone();
        let mut engine = GameEngine::new_with_inventory_rules(state, 1, rules.clone());

        let stale_events =
            engine.dispatch(GameCommand::Item(Box::new(ItemCommand::BuyItem { quote })));

        assert!(
            matches!(stale_events.as_slice(), [GameEvent::Item(event)] if matches!(
                event.as_ref(), ItemEvent::ItemCommandRejected { .. }
            ))
        );
        assert_eq!(engine.state().money, before.money);
        assert_eq!(engine.state().inventory, before.inventory);
        assert_eq!(engine.state().shops, before.shops);

        let fresh_quote = engine
            .state()
            .shops
            .get(&shop_id)
            .unwrap()
            .quote_buy(&item, 2)
            .unwrap();
        let mut low_funds_state = before;
        low_funds_state.money = Money::new(1).unwrap();
        let before_funds = low_funds_state.clone();
        let mut poor_engine = GameEngine::new_with_inventory_rules(low_funds_state, 1, rules);

        let funds_events =
            poor_engine.dispatch(GameCommand::Item(Box::new(ItemCommand::BuyItem {
                quote: fresh_quote,
            })));

        assert!(
            matches!(funds_events.as_slice(), [GameEvent::Item(event)] if matches!(
                event.as_ref(), ItemEvent::ItemCommandRejected { .. }
            ))
        );
        assert_eq!(poor_engine.state().money, before_funds.money);
        assert_eq!(poor_engine.state().inventory, before_funds.inventory);
        assert_eq!(poor_engine.state().shops, before_funds.shops);
    }

    #[test]
    fn purchase_event_replay_should_reject_a_stale_inventory_snapshot() {
        let (mut state, rules, quote) = fixture();
        let shop_id = id("academy.shop.apothecary");
        let shop_before = state.shops.get(&shop_id).unwrap().clone();
        let event = handle_buy_item(&state.inventory, state.money, &state.shops, &rules, &quote);
        let ItemEvent::ItemPurchased {
            current_shop,
            current_inventory,
            receipt,
            ..
        } = &event
        else {
            panic!("purchase fixture should produce a completed event");
        };
        state
            .inventory
            .add_stack(id("academy.item.potion"), 1, &rules)
            .unwrap();
        let inventory_before = state.inventory.clone();
        let balance_before = state.money;

        apply_purchase_event(&mut state, &rules, &event);

        assert_eq!(state.money, balance_before);
        assert_eq!(state.inventory, inventory_before);
        assert_eq!(state.shops.get(&shop_id), Some(&shop_before));
        assert_ne!(state.inventory, **current_inventory);
        assert_ne!(state.shops.get(&shop_id), Some(current_shop.as_ref()));
        assert_eq!(receipt.balance_after, Money::new(6).unwrap());
    }

    #[test]
    fn sale_event_replay_should_reject_a_stale_inventory_snapshot() {
        let (mut state, rules, _) = fixture();
        let item = id("academy.item.potion");
        let shop_id = id("academy.shop.apothecary");
        state.inventory.add_stack(item.clone(), 2, &rules).unwrap();
        state
            .shops
            .get_mut(&shop_id)
            .unwrap()
            .set_buyback_price(&item, Money::new(3).unwrap(), PriceModifiers::default())
            .unwrap();
        let quote = state
            .shops
            .get(&shop_id)
            .unwrap()
            .quote_sell(&item, 1)
            .unwrap();
        let mut engine = GameEngine::new_with_inventory_rules(state, 1, rules.clone());
        let event = handle_sell_item(
            &engine.state().inventory,
            &engine.state().equipment,
            engine.state().money,
            &engine.state().shops,
            &rules,
            &quote,
            None,
        );
        let ItemEvent::ItemSold {
            current_inventory, ..
        } = &event
        else {
            panic!("sale fixture should produce a completed event");
        };
        let stale_command =
            GameCommand::Item(Box::new(ItemCommand::AddStack { item, quantity: 1 }));
        engine.dispatch(stale_command);
        let mut replay_state = engine.state().clone();
        let inventory_before_replay = replay_state.inventory.clone();
        let money_before_replay = replay_state.money;
        let shop_before_replay = replay_state.shops.clone();

        apply_sale_event(&mut replay_state, &rules, &event);

        assert_ne!(inventory_before_replay, **current_inventory);
        assert_eq!(replay_state.money, money_before_replay);
        assert_eq!(replay_state.inventory, inventory_before_replay);
        assert_eq!(replay_state.shops, shop_before_replay);
    }

    #[test]
    fn purchase_handler_rejects_a_quote_for_an_unknown_shop() {
        let (state, rules, quote) = fixture();
        let mut shops = state.shops.clone();
        shops.clear();

        let event = handle_buy_item(&state.inventory, state.money, &shops, &rules, &quote);

        assert!(matches!(event, ItemEvent::ItemCommandRejected { .. }));
        assert_eq!(state.shops.len(), 1);
    }
}
