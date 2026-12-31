//! Serializable shop products, revisioned quotes, and atomic transactions.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::{ContentId, EconomyError, Money, PriceModifiers};
use crate::{
    WorldClock,
    simulation::{Weekday, WeeklyHours},
};

/// A shop purchase quote tied to the shop's current revision.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PurchaseQuote {
    shop: ContentId,
    item: ContentId,
    quantity: u32,
    total: Money,
    revision: u64,
    #[serde(default, skip_serializing_if = "is_zero_adjustment")]
    regional_adjustment: i16,
}

#[expect(
    clippy::trivially_copy_pass_by_ref,
    reason = "serde passes fields by reference"
)]
const fn is_zero_adjustment(value: &i16) -> bool {
    *value == 0
}

impl PurchaseQuote {
    /// Returns the regional price adjustment included in this quote.
    #[must_use]
    pub const fn regional_adjustment(&self) -> i16 {
        self.regional_adjustment
    }
    /// Returns the quoted shop identifier.
    #[must_use]
    pub const fn shop(&self) -> &ContentId {
        &self.shop
    }

    /// Returns the quoted item identifier.
    #[must_use]
    pub const fn item(&self) -> &ContentId {
        &self.item
    }

    /// Returns the requested quantity.
    #[must_use]
    pub const fn quantity(&self) -> u32 {
        self.quantity
    }

    /// Returns the total in minor currency units.
    #[must_use]
    pub const fn total(&self) -> Money {
        self.total
    }
}

/// The completed result of a validated shop purchase.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PurchaseReceipt {
    /// Purchased item.
    pub item: ContentId,
    /// Number of copies purchased.
    pub quantity: u32,
    /// Total amount paid.
    pub total: Money,
    /// Player balance before the purchase.
    pub balance_before: Money,
    /// Player balance after the purchase.
    pub balance_after: Money,
    /// Shop stock remaining after the purchase.
    pub stock_remaining: u32,
}

/// A shop's optional, content-defined price for buying an owned item back.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
struct BuybackPrice {
    base_unit_price: Money,
    modifiers: PriceModifiers,
}

/// A sale quote tied to the shop's current buyback policy and revision.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SaleQuote {
    shop: ContentId,
    item: ContentId,
    quantity: u32,
    total: Money,
    revision: u64,
}

impl SaleQuote {
    /// Returns the quoted shop identifier.
    #[must_use]
    pub const fn shop(&self) -> &ContentId {
        &self.shop
    }

    /// Returns the sold item identifier.
    #[must_use]
    pub const fn item(&self) -> &ContentId {
        &self.item
    }

    /// Returns the number of copies being sold.
    #[must_use]
    pub const fn quantity(&self) -> u32 {
        self.quantity
    }

    /// Returns the proceeds in minor currency units.
    #[must_use]
    pub const fn total(&self) -> Money {
        self.total
    }
}

/// The completed result of a validated shop sale.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SaleReceipt {
    /// Sold item.
    pub item: ContentId,
    /// Number of copies sold.
    pub quantity: u32,
    /// Total amount credited.
    pub total: Money,
    /// Player balance before the sale.
    pub balance_before: Money,
    /// Player balance after the sale.
    pub balance_after: Money,
    /// Shop stock after the sale.
    pub stock_after: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct ShopProduct {
    quantity: u32,
    base_unit_price: Money,
    modifiers: PriceModifiers,
    #[serde(default)]
    buyback: Option<BuybackPrice>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    required_option: Option<ContentId>,
}

/// Serializable shop stock and its monotonically increasing revision.
///
/// A successful purchase, restock, or price change increments the revision.
/// Quotes made against an earlier revision are rejected before balances or
/// stock change.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Shop {
    id: ContentId,
    revision: u64,
    products: BTreeMap<ContentId, ShopProduct>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    opening_hours: Vec<WeeklyHours>,
}

impl Shop {
    /// Creates a shop with no products and revision zero.
    #[must_use]
    pub const fn new(id: ContentId) -> Self {
        Self {
            id,
            revision: 0,
            products: BTreeMap::new(),
            opening_hours: Vec::new(),
        }
    }

    /// Sets the authored opening windows while building a shop.
    #[must_use]
    pub fn with_opening_hours(mut self, hours: Vec<WeeklyHours>) -> Self {
        self.opening_hours = hours;
        self
    }

    /// Returns the authored opening windows. An empty list means always open.
    #[must_use]
    pub fn opening_hours(&self) -> &[WeeklyHours] {
        &self.opening_hours
    }

    /// Tests whether transactions are available at this world time.
    #[must_use]
    pub fn is_open(&self, clock: WorldClock) -> bool {
        self.opening_hours.is_empty()
            || self
                .opening_hours
                .iter()
                .any(|window| window.includes(clock))
    }

    /// Finds the next opening within one week, including the current minute.
    #[must_use]
    pub fn next_open(&self, clock: WorldClock) -> Option<WorldClock> {
        if self.is_open(clock) {
            return Some(clock);
        }
        let day = clock.total_minutes / 1440;
        (0..=7)
            .filter_map(|offset| day.checked_add(offset))
            .flat_map(|day| {
                self.opening_hours.iter().filter_map(move |window| {
                    if !window.weekdays.contains(&Weekday::from_day(day)) {
                        return None;
                    }
                    let minute = day
                        .checked_mul(1440)?
                        .checked_add(u64::from(window.opens))?;
                    (minute > clock.total_minutes).then_some(minute)
                })
            })
            .min()
            .map(|total_minutes| WorldClock { total_minutes })
    }

    /// Returns this shop's stable content identifier.
    #[must_use]
    pub const fn id(&self) -> &ContentId {
        &self.id
    }

    /// Returns the current shop revision.
    #[must_use]
    pub const fn revision(&self) -> u64 {
        self.revision
    }

    /// Returns the current stock for an item, or `None` when it is not sold.
    #[must_use]
    pub fn stock(&self, item: &ContentId) -> Option<u32> {
        self.products.get(item).map(|product| product.quantity)
    }

    /// Adds a product definition with its current stock and price rules.
    ///
    /// # Errors
    ///
    /// Returns [`EconomyError::ProductAlreadyDefined`] for a duplicate item or
    /// [`EconomyError::RevisionExhausted`] if the shop revision cannot advance.
    pub fn define_product(
        &mut self,
        item: ContentId,
        quantity: u32,
        base_unit_price: Money,
        modifiers: PriceModifiers,
    ) -> Result<(), EconomyError> {
        if self.products.contains_key(&item) {
            return Err(EconomyError::ProductAlreadyDefined(item));
        }
        let next_revision = self.next_revision()?;
        self.products.insert(
            item,
            ShopProduct {
                quantity,
                base_unit_price,
                modifiers,
                buyback: None,
                required_option: None,
            },
        );
        self.revision = next_revision;
        Ok(())
    }

    /// Returns the source choice required to purchase a product, if any.
    #[must_use]
    pub fn purchase_requirement(&self, item: &ContentId) -> Option<&ContentId> {
        self.products.get(item)?.required_option.as_ref()
    }

    /// Restricts purchases of a product to characters with the given source choice.
    ///
    /// Changing access advances the revision and invalidates outstanding quotes.
    ///
    /// # Errors
    /// Returns an error for an unknown product or an exhausted revision.
    pub fn set_purchase_requirement(
        &mut self,
        item: &ContentId,
        required_option: ContentId,
    ) -> Result<(), EconomyError> {
        let next_revision = self.next_revision()?;
        let product = self
            .products
            .get_mut(item)
            .ok_or_else(|| EconomyError::ProductNotFound(item.clone()))?;
        product.required_option = Some(required_option);
        self.revision = next_revision;
        Ok(())
    }

    /// Replaces stock for a defined product and advances the shop revision.
    ///
    /// # Errors
    ///
    /// Returns [`EconomyError::ProductNotFound`] for an unknown item or
    /// [`EconomyError::RevisionExhausted`] if the revision cannot advance.
    pub fn set_stock(&mut self, item: &ContentId, quantity: u32) -> Result<(), EconomyError> {
        let next_revision = self.next_revision()?;
        let product = self
            .products
            .get_mut(item)
            .ok_or_else(|| EconomyError::ProductNotFound(item.clone()))?;
        product.quantity = quantity;
        self.revision = next_revision;
        Ok(())
    }

    /// Preserves the revision count when several replenishments are coalesced.
    pub(crate) fn replenish_stock(
        &mut self,
        item: &ContentId,
        quantity: u32,
        revisions: u64,
    ) -> Result<(), EconomyError> {
        let next = self
            .revision
            .checked_add(revisions)
            .ok_or(EconomyError::RevisionExhausted)?;
        let product = self
            .products
            .get_mut(item)
            .ok_or_else(|| EconomyError::ProductNotFound(item.clone()))?;
        product.quantity = quantity;
        self.revision = next;
        Ok(())
    }

    /// Replaces price rules for a defined product and advances the shop revision.
    ///
    /// # Errors
    ///
    /// Returns [`EconomyError::ProductNotFound`] for an unknown item or
    /// [`EconomyError::RevisionExhausted`] if the revision cannot advance.
    pub fn set_price(
        &mut self,
        item: &ContentId,
        base_unit_price: Money,
        modifiers: PriceModifiers,
    ) -> Result<(), EconomyError> {
        let next_revision = self.next_revision()?;
        let product = self
            .products
            .get_mut(item)
            .ok_or_else(|| EconomyError::ProductNotFound(item.clone()))?;
        product.base_unit_price = base_unit_price;
        product.modifiers = modifiers;
        self.revision = next_revision;
        Ok(())
    }

    /// Configures the optional price this shop pays to buy the item back.
    ///
    /// Products without a buyback policy cannot be sold to this shop. Updating
    /// the policy advances the shop revision and invalidates outstanding
    /// purchase and sale quotes.
    ///
    /// # Errors
    ///
    /// Returns [`EconomyError::ProductNotFound`] for an unknown item or
    /// [`EconomyError::RevisionExhausted`] if the shop revision cannot advance.
    pub fn set_buyback_price(
        &mut self,
        item: &ContentId,
        base_unit_price: Money,
        modifiers: PriceModifiers,
    ) -> Result<(), EconomyError> {
        let next_revision = self.next_revision()?;
        let product = self
            .products
            .get_mut(item)
            .ok_or_else(|| EconomyError::ProductNotFound(item.clone()))?;
        product.buyback = Some(BuybackPrice {
            base_unit_price,
            modifiers,
        });
        self.revision = next_revision;
        Ok(())
    }

    /// Quotes a purchase at the shop's current price and stock.
    ///
    /// # Errors
    ///
    /// Returns an error when the quantity is zero, the item is not sold, stock
    /// is insufficient, or the total price overflows.
    pub fn quote_buy(
        &self,
        item: &ContentId,
        quantity: u32,
    ) -> Result<PurchaseQuote, EconomyError> {
        self.quote_buy_with_adjustment(item, quantity, 0)
    }

    /// Quotes a purchase with a regional faction adjustment in basis points.
    ///
    /// # Errors
    /// Returns an error for an invalid adjustment, unavailable stock, or overflow.
    pub fn quote_buy_with_adjustment(
        &self,
        item: &ContentId,
        quantity: u32,
        regional_adjustment: i16,
    ) -> Result<PurchaseQuote, EconomyError> {
        if !(-9000..=20000).contains(&regional_adjustment) {
            return Err(EconomyError::StaleQuote);
        }
        if quantity == 0 {
            return Err(EconomyError::InvalidQuantity);
        }
        let product = self
            .products
            .get(item)
            .ok_or_else(|| EconomyError::ProductNotFound(item.clone()))?;
        if quantity > product.quantity {
            return Err(EconomyError::InsufficientStock {
                item: item.clone(),
                available: product.quantity,
                requested: quantity,
            });
        }
        let mut modifiers = product.modifiers;
        modifiers.faction =
            u32::try_from(i64::from(modifiers.faction) + i64::from(regional_adjustment))
                .map_err(|_| EconomyError::ArithmeticOverflow)?;
        let unit_price = modifiers.apply(product.base_unit_price)?;
        let total = unit_price.checked_mul(quantity)?;
        Ok(PurchaseQuote {
            shop: self.id.clone(),
            item: item.clone(),
            quantity,
            total,
            revision: self.revision,
            regional_adjustment,
        })
    }

    /// Quotes a sale using the product's optional content-defined buyback price.
    ///
    /// # Errors
    ///
    /// Returns an error when the quantity is zero, the product is unknown, the
    /// shop has no buyback policy, or the total overflows.
    pub fn quote_sell(&self, item: &ContentId, quantity: u32) -> Result<SaleQuote, EconomyError> {
        if quantity == 0 {
            return Err(EconomyError::InvalidQuantity);
        }
        let product = self
            .products
            .get(item)
            .ok_or_else(|| EconomyError::ProductNotFound(item.clone()))?;
        let buyback = product
            .buyback
            .ok_or_else(|| EconomyError::SaleNotAccepted(item.clone()))?;
        let unit_price = buyback.modifiers.apply(buyback.base_unit_price)?;
        let total = unit_price.checked_mul(quantity)?;
        Ok(SaleQuote {
            shop: self.id.clone(),
            item: item.clone(),
            quantity,
            total,
            revision: self.revision,
        })
    }

    /// Validates and completes a purchase as one atomic shop-and-balance change.
    ///
    /// # Errors
    ///
    /// Returns [`EconomyError::StaleQuote`] if stock or pricing changed after
    /// the quote, [`EconomyError::InsufficientFunds`] when the player cannot
    /// pay, or another quote/stock/arithmetic error. On every error, the shop
    /// and `balance` remain unchanged.
    pub fn purchase(
        &mut self,
        quote: &PurchaseQuote,
        balance: &mut Money,
    ) -> Result<PurchaseReceipt, EconomyError> {
        if quote.shop != self.id || quote.revision != self.revision {
            return Err(EconomyError::StaleQuote);
        }
        let current_quote =
            self.quote_buy_with_adjustment(&quote.item, quote.quantity, quote.regional_adjustment)?;
        if current_quote != *quote {
            return Err(EconomyError::StaleQuote);
        }
        let balance_before = *balance;
        let balance_after = balance_before.checked_sub(quote.total)?;
        let next_revision = self.next_revision()?;
        let product = self
            .products
            .get_mut(&quote.item)
            .ok_or_else(|| EconomyError::ProductNotFound(quote.item.clone()))?;
        let stock_remaining = product.quantity - quote.quantity;
        product.quantity = stock_remaining;
        self.revision = next_revision;
        *balance = balance_after;
        Ok(PurchaseReceipt {
            item: quote.item.clone(),
            quantity: quote.quantity,
            total: quote.total,
            balance_before,
            balance_after,
            stock_remaining,
        })
    }

    /// Validates and completes a sale as one atomic shop-and-balance change.
    ///
    /// # Errors
    ///
    /// Returns [`EconomyError::StaleQuote`] when the quote no longer matches,
    /// [`EconomyError::ArithmeticOverflow`] if the player's balance would
    /// overflow, or another quote or stock error. On every error the shop and
    /// balance remain unchanged.
    pub fn sell(
        &mut self,
        quote: &SaleQuote,
        balance: &mut Money,
    ) -> Result<SaleReceipt, EconomyError> {
        if quote.shop != self.id || quote.revision != self.revision {
            return Err(EconomyError::StaleQuote);
        }
        let current_quote = self.quote_sell(&quote.item, quote.quantity)?;
        if current_quote != *quote {
            return Err(EconomyError::StaleQuote);
        }
        let balance_before = *balance;
        let balance_after = balance_before.checked_add(quote.total)?;
        let stock_after = self
            .products
            .get(&quote.item)
            .ok_or_else(|| EconomyError::ProductNotFound(quote.item.clone()))?
            .quantity
            .checked_add(quote.quantity)
            .ok_or_else(|| EconomyError::StockOverflow(quote.item.clone()))?;
        let next_revision = self.next_revision()?;

        let product = self
            .products
            .get_mut(&quote.item)
            .ok_or_else(|| EconomyError::ProductNotFound(quote.item.clone()))?;
        product.quantity = stock_after;
        self.revision = next_revision;
        *balance = balance_after;
        Ok(SaleReceipt {
            item: quote.item.clone(),
            quantity: quote.quantity,
            total: quote.total,
            balance_before,
            balance_after,
            stock_after,
        })
    }

    fn next_revision(&self) -> Result<u64, EconomyError> {
        self.revision
            .checked_add(1)
            .ok_or(EconomyError::RevisionExhausted)
    }
}
