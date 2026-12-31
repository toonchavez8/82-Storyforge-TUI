//! Shop entries, quotes, and transactions.

use super::{
    App, ContentId, Focus, ItemCommand, ItemInstanceId, Money, PriceModifiers, Result, Screen,
    shop_entries_for_definition,
};

/// Whether the shop screen lists products to buy or owned items to sell.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) enum ShopMode {
    #[default]
    Buy,
    Sell,
}

/// Display data derived from an active campaign shop and current inventory.
#[derive(Debug, Clone)]
pub(crate) struct ShopEntry {
    pub(crate) shop_id: ContentId,
    pub(crate) shop_title: String,
    pub(crate) item_id: ContentId,
    pub(crate) item_title: String,
    pub(crate) description: String,
    pub(crate) stock: u32,
    pub(crate) owned_quantity: u32,
    pub(crate) max_quantity: u32,
    pub(crate) unique_instance: Option<ItemInstanceId>,
    pub(crate) unit_price: Option<Money>,
    pub(crate) modifiers: PriceModifiers,
    pub(crate) price_error: Option<String>,
    pub(crate) blocked_reason: Option<String>,
}

impl App {
    /// Returns shop rows available at the authoritative current world location.
    #[must_use]
    pub(crate) fn shop_entries(&self) -> Vec<ShopEntry> {
        let state = self.engine.state();
        let Some(world) = state.world.as_ref() else {
            return Vec::new();
        };
        if world.journey.is_some() {
            return Vec::new();
        }
        let Some(campaign) = self.campaign.as_ref() else {
            return Vec::new();
        };
        let owned_entries = if self.shop_mode == ShopMode::Sell {
            self.inventory_entries()
        } else {
            Vec::new()
        };
        campaign
            .shops
            .shops
            .iter()
            .filter(|shop| {
                shop.location == world.current_location
                    && state
                        .shops
                        .get(&shop.id)
                        .is_some_and(|shop| shop.is_open(world.clock))
            })
            .flat_map(|definition| {
                shop_entries_for_definition(
                    state,
                    campaign,
                    definition,
                    self.shop_mode,
                    &owned_entries,
                )
            })
            .collect()
    }

    /// Returns the selected row's current, revision-bound total quote.
    pub(crate) fn shop_quote_total(&self, entry: &ShopEntry) -> Result<Money, String> {
        let quantity = self.shop_quantity.min(entry.max_quantity).max(1);
        let shop = self
            .engine
            .state()
            .shops
            .get(&entry.shop_id)
            .ok_or_else(|| format!("shop `{}` is not available", entry.shop_id))?;
        match self.shop_mode {
            ShopMode::Buy => shop
                .quote_buy_with_adjustment(
                    &entry.item_id,
                    quantity,
                    self.engine
                        .social_rules()
                        .regions
                        .shop_adjustment(self.engine.state(), &entry.shop_id),
                )
                .map(|quote| quote.total())
                .map_err(|error| error.to_string()),
            ShopMode::Sell => shop
                .quote_sell(&entry.item_id, quantity)
                .map(|quote| quote.total())
                .map_err(|error| error.to_string()),
        }
    }

    pub(in crate::app) fn move_shop_selection(&mut self, direction: isize) {
        let count = self.shop_entries().len();
        if count == 0 {
            self.shop_selected = 0;
            self.shop_quantity = 1;
            return;
        }
        self.shop_selected = self
            .shop_selected
            .saturating_add_signed(direction)
            .min(count - 1);
        self.shop_quantity = 1;
    }

    pub(in crate::app) fn adjust_shop_quantity(&mut self, direction: isize) {
        let Some(entry) = self.shop_entries().get(self.shop_selected).cloned() else {
            self.shop_quantity = 1;
            return;
        };
        let maximum = entry.max_quantity.max(1);
        self.shop_quantity = self
            .shop_quantity
            .saturating_add_signed(i32::try_from(direction).unwrap_or(0))
            .clamp(1, maximum);
    }

    pub(in crate::app) fn confirm_shop_selection(&mut self) {
        let Some(entry) = self.shop_entries().get(self.shop_selected).cloned() else {
            self.creation_message = Some(match self.shop_mode {
                ShopMode::Buy => "No products are available at this location.".to_owned(),
                ShopMode::Sell => "No owned items are accepted by this shop.".to_owned(),
            });
            return;
        };
        if let Some(reason) = entry.blocked_reason {
            self.creation_message = Some(reason);
            return;
        }
        if let Some(reason) = entry.price_error {
            self.creation_message = Some(reason);
            return;
        }

        let quantity = self.shop_quantity.min(entry.max_quantity).max(1);
        let command = (|| {
            let shop = self
                .engine
                .state()
                .shops
                .get(&entry.shop_id)
                .ok_or_else(|| format!("shop `{}` is not available", entry.shop_id))?;
            match self.shop_mode {
                ShopMode::Buy => shop
                    .quote_buy_with_adjustment(
                        &entry.item_id,
                        quantity,
                        self.engine
                            .social_rules()
                            .regions
                            .shop_adjustment(self.engine.state(), &entry.shop_id),
                    )
                    .map(|quote| ItemCommand::BuyItem { quote })
                    .map_err(|error| error.to_string()),
                ShopMode::Sell => shop
                    .quote_sell(&entry.item_id, quantity)
                    .map(|quote| match entry.unique_instance {
                        Some(instance) => ItemCommand::SellUniqueItem { quote, instance },
                        None => ItemCommand::SellStack { quote },
                    })
                    .map_err(|error| error.to_string()),
            }
        })();
        let (command, success) = match (self.shop_mode, command) {
            (_, Err(reason)) => {
                self.creation_message = Some(reason);
                return;
            }
            (ShopMode::Buy, Ok(command)) => (command, "Purchase completed."),
            (ShopMode::Sell, Ok(command)) => (command, "Sale completed."),
        };
        self.dispatch_inventory_command(command, success);
    }

    pub(in crate::app) fn preview_shop_opening(&mut self) {
        let state = self.engine.state();
        let minutes = state.world.as_ref().and_then(|world| {
            if world.journey.is_some() {
                return None;
            }
            self.campaign
                .as_ref()?
                .shops
                .shops
                .iter()
                .filter(|shop| shop.location == world.current_location)
                .filter_map(|shop| state.shops.get(&shop.id))
                .filter(|shop| !shop.is_open(world.clock))
                .filter_map(|shop| shop.next_open(world.clock))
                .map(|next| next.total_minutes.saturating_sub(world.clock.total_minutes))
                .filter(|minutes| *minutes > 0)
                .min()
                .and_then(|minutes| u32::try_from(minutes.min(1440)).ok())
        });
        if let Some(minutes) = minutes {
            self.wait_custom_minutes = Some(minutes);
            self.screen = Screen::Wait;
            self.creation_message = None;
            self.select_focus(Focus::Actions);
        } else {
            self.creation_message = Some("No closed shop has a known opening here.".into());
        }
    }
}
