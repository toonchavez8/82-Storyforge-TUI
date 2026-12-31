//! Currency and shop transaction types for deterministic campaign economies.

mod money;
mod shop;

use crate::ContentId;

pub use money::{Money, PriceModifiers};
pub use shop::{PurchaseQuote, PurchaseReceipt, SaleQuote, SaleReceipt, Shop};

/// Failures while quoting or applying currency and shop transactions.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum EconomyError {
    /// A serialized or constructed amount was negative.
    #[error("money cannot be negative: {0} minor units")]
    NegativeMoney(i64),
    /// Integer arithmetic exceeded the supported range.
    #[error("currency arithmetic overflowed")]
    ArithmeticOverflow,
    /// A purchase or quote requested zero copies.
    #[error("transaction quantity must be greater than zero")]
    InvalidQuantity,
    /// The requested item does not have a shop product definition.
    #[error("shop does not sell `{0}`")]
    ProductNotFound(ContentId),
    /// A product was defined more than once.
    #[error("shop product `{0}` is already defined")]
    ProductAlreadyDefined(ContentId),
    /// The shop does not accept this product for resale.
    #[error("shop does not buy back `{0}`")]
    SaleNotAccepted(ContentId),
    /// Current stock cannot satisfy the requested quantity.
    #[error("shop has {available} copies of `{item}`, requested {requested}")]
    InsufficientStock {
        /// Item requested by the player.
        item: ContentId,
        /// Copies currently in stock.
        available: u32,
        /// Copies requested.
        requested: u32,
    },
    /// A balance is too small to cover a transaction.
    #[error("balance {available:?} cannot cover total {required:?}")]
    InsufficientFunds {
        /// Current balance.
        available: Money,
        /// Required amount.
        required: Money,
    },
    /// Quote no longer matches the shop's current stock or price revision.
    #[error("shop quote is stale; request a current quote")]
    StaleQuote,
    /// The shop revision cannot be incremented safely.
    #[error("shop revision counter is exhausted")]
    RevisionExhausted,
    /// The shop's stock counter cannot represent the sale quantity.
    #[error("shop stock for `{0}` would overflow")]
    StockOverflow(ContentId),
}

#[cfg(test)]
mod tests {
    use super::{EconomyError, Money, PriceModifiers, Shop};
    use crate::ContentId;

    fn id(value: &str) -> ContentId {
        ContentId::new(value).expect("test IDs are valid")
    }

    fn money(minor_units: i64) -> Money {
        Money::new(minor_units).expect("test money is non-negative")
    }

    fn make_shop() -> Shop {
        let mut shop = Shop::new(id("shop.apothecary"));
        shop.define_product(id("item.potion"), 5, money(100), PriceModifiers::default())
            .expect("test product is valid");
        shop
    }

    #[test]
    fn money_rejects_negative_values_and_checked_arithmetic_overflow() {
        assert_eq!(Money::new(-1), Err(EconomyError::NegativeMoney(-1)));
        assert_eq!(
            money(i64::MAX).checked_add(money(1)),
            Err(EconomyError::ArithmeticOverflow)
        );
    }

    #[test]
    fn price_modifiers_use_ordered_integer_basis_point_rounding() {
        let modifiers = PriceModifiers {
            shop_markup: 15_000,
            scarcity: 10_000,
            faction: 8_000,
            relationship: 10_000,
            difficulty: 10_000,
            minimum_legal_price: money(1),
        };

        assert_eq!(modifiers.apply(money(100)).unwrap(), money(120));
        assert_eq!(
            PriceModifiers::default().apply(Money::ZERO).unwrap(),
            money(1)
        );
    }

    #[test]
    fn quote_price_multiplies_minor_units_without_float_rounding() {
        let shop = make_shop();

        let quote = shop.quote_buy(&id("item.potion"), 3).unwrap();

        assert_eq!(quote.total(), money(300));
    }

    #[test]
    fn purchase_debits_balance_and_stock_together() {
        let mut shop = make_shop();
        let quote = shop.quote_buy(&id("item.potion"), 2).unwrap();
        let mut balance = money(500);

        let receipt = shop.purchase(&quote, &mut balance).unwrap();

        assert_eq!(receipt.balance_after, money(300));
        assert_eq!(balance, money(300));
        assert_eq!(receipt.stock_remaining, 3);
        assert_eq!(shop.stock(&id("item.potion")), Some(3));
    }

    #[test]
    fn configured_buyback_quote_credits_money_and_returns_stock() {
        let mut shop = make_shop();
        shop.set_buyback_price(&id("item.potion"), money(40), PriceModifiers::default())
            .unwrap();
        let quote = shop.quote_sell(&id("item.potion"), 2).unwrap();
        let mut balance = money(10);

        let receipt = shop.sell(&quote, &mut balance).unwrap();

        assert_eq!(quote.total(), money(80));
        assert_eq!(receipt.balance_before, money(10));
        assert_eq!(receipt.balance_after, money(90));
        assert_eq!(receipt.stock_after, 7);
        assert_eq!(balance, money(90));
        assert_eq!(shop.stock(&id("item.potion")), Some(7));
    }

    #[test]
    fn sale_quotes_require_buyback_policy_and_become_stale_after_policy_changes() {
        let mut shop = make_shop();
        assert_eq!(
            shop.quote_sell(&id("item.potion"), 1),
            Err(EconomyError::SaleNotAccepted(id("item.potion")))
        );
        shop.set_buyback_price(&id("item.potion"), money(40), PriceModifiers::default())
            .unwrap();
        let stale_quote = shop.quote_sell(&id("item.potion"), 1).unwrap();
        shop.set_buyback_price(&id("item.potion"), money(30), PriceModifiers::default())
            .unwrap();
        let before = shop.clone();
        let mut balance = money(10);

        assert_eq!(
            shop.sell(&stale_quote, &mut balance),
            Err(EconomyError::StaleQuote)
        );
        assert_eq!(shop, before);
        assert_eq!(balance, money(10));
    }

    #[test]
    fn purchase_rejects_stale_stock_or_price_quotes_without_mutation() {
        let mut shop = make_shop();
        let stale_stock_quote = shop.quote_buy(&id("item.potion"), 2).unwrap();
        shop.set_stock(&id("item.potion"), 4).unwrap();

        let before = shop.clone();
        let mut balance = money(500);
        assert_eq!(
            shop.purchase(&stale_stock_quote, &mut balance),
            Err(EconomyError::StaleQuote)
        );
        assert_eq!(shop, before);
        assert_eq!(balance, money(500));

        let mut price_shop = make_shop();
        let stale_price_quote = price_shop.quote_buy(&id("item.potion"), 1).unwrap();
        price_shop
            .set_price(&id("item.potion"), money(120), PriceModifiers::default())
            .unwrap();
        let before_price_attempt = price_shop.clone();
        let mut price_balance = money(500);
        assert_eq!(
            price_shop.purchase(&stale_price_quote, &mut price_balance),
            Err(EconomyError::StaleQuote)
        );
        assert_eq!(price_shop, before_price_attempt);
        assert_eq!(price_balance, money(500));
    }

    #[test]
    fn failed_purchase_preserves_shop_when_balance_or_stock_is_insufficient() {
        let mut shop = make_shop();
        let quote = shop.quote_buy(&id("item.potion"), 2).unwrap();
        let before = shop.clone();
        let mut balance = money(199);

        assert_eq!(
            shop.purchase(&quote, &mut balance),
            Err(EconomyError::InsufficientFunds {
                available: money(199),
                required: money(200),
            })
        );
        assert_eq!(shop, before);
        assert_eq!(balance, money(199));
        assert!(matches!(
            shop.quote_buy(&id("item.potion"), 6),
            Err(EconomyError::InsufficientStock { .. })
        ));
    }
}
