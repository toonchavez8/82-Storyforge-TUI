//! Currency values and deterministic integer price modifiers.

use serde::{Deserialize, Serialize};

use super::EconomyError;

const BASIS_POINTS: u128 = 10_000;

/// A non-negative amount of campaign currency in its smallest unit.
///
/// The active campaign chooses what one unit represents. Keeping the value in
/// an integer avoids rounding errors when prices and balances are saved.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(try_from = "i64", into = "i64")]
pub struct Money(i64);

impl Money {
    /// The zero balance.
    pub const ZERO: Self = Self(0);

    /// Creates an amount from the campaign's smallest currency unit.
    ///
    /// # Errors
    ///
    /// Returns [`EconomyError::NegativeMoney`] when `minor_units` is negative.
    pub fn new(minor_units: i64) -> Result<Self, EconomyError> {
        if minor_units < 0 {
            return Err(EconomyError::NegativeMoney(minor_units));
        }
        Ok(Self(minor_units))
    }

    /// Returns the amount in the campaign's smallest currency unit.
    #[must_use]
    pub const fn minor_units(self) -> i64 {
        self.0
    }

    /// Adds two amounts, rejecting values outside the supported range.
    ///
    /// # Errors
    ///
    /// Returns [`EconomyError::ArithmeticOverflow`] when the sum does not fit
    /// in an `i64`.
    pub fn checked_add(self, other: Self) -> Result<Self, EconomyError> {
        self.0
            .checked_add(other.0)
            .map(Self)
            .ok_or(EconomyError::ArithmeticOverflow)
    }

    /// Subtracts an amount without allowing a negative balance.
    ///
    /// # Errors
    ///
    /// Returns [`EconomyError::InsufficientFunds`] when `other` exceeds this
    /// amount.
    pub fn checked_sub(self, other: Self) -> Result<Self, EconomyError> {
        let Some(remaining) = self.0.checked_sub(other.0) else {
            return Err(EconomyError::ArithmeticOverflow);
        };
        if remaining < 0 {
            return Err(EconomyError::InsufficientFunds {
                available: self,
                required: other,
            });
        }
        Ok(Self(remaining))
    }

    pub(super) fn checked_mul(self, quantity: u32) -> Result<Self, EconomyError> {
        let total = i128::from(self.0) * i128::from(quantity);
        i64::try_from(total)
            .map(Self)
            .map_err(|_| EconomyError::ArithmeticOverflow)
    }
}

impl From<Money> for i64 {
    fn from(value: Money) -> Self {
        value.0
    }
}

impl TryFrom<i64> for Money {
    type Error = EconomyError;

    fn try_from(value: i64) -> Result<Self, Self::Error> {
        Self::new(value)
    }
}

/// Integer price adjustments applied in the order defined by Guide 13.
///
/// Each field is a multiplier in basis points: `10_000` keeps the amount
/// unchanged, `12_500` increases it by 25%, and `8_000` reduces it by 20%.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct PriceModifiers {
    /// Shop markup applied first.
    pub shop_markup: u32,
    /// Scarcity or world-phase multiplier.
    pub scarcity: u32,
    /// Faction multiplier.
    pub faction: u32,
    /// Relationship multiplier.
    pub relationship: u32,
    /// Difficulty multiplier.
    pub difficulty: u32,
    /// Lowest legal price after all multipliers.
    pub minimum_legal_price: Money,
}

impl Default for PriceModifiers {
    fn default() -> Self {
        Self {
            shop_markup: 10_000,
            scarcity: 10_000,
            faction: 10_000,
            relationship: 10_000,
            difficulty: 10_000,
            minimum_legal_price: Money(1),
        }
    }
}

impl PriceModifiers {
    /// Applies price modifiers with deterministic half-up rounding at each tier.
    ///
    /// The order is shop markup, scarcity, faction, relationship, difficulty,
    /// then the minimum legal price.
    ///
    /// # Errors
    ///
    /// Returns [`EconomyError::ArithmeticOverflow`] if any adjusted amount
    /// cannot fit in the supported currency range.
    pub fn apply(self, base_price: Money) -> Result<Money, EconomyError> {
        let mut price = base_price;
        for multiplier in [
            self.shop_markup,
            self.scarcity,
            self.faction,
            self.relationship,
            self.difficulty,
        ] {
            let scaled = u128::try_from(price.0)
                .map_err(|_| EconomyError::NegativeMoney(price.0))?
                .checked_mul(u128::from(multiplier))
                .ok_or(EconomyError::ArithmeticOverflow)?;
            let rounded = scaled
                .checked_add(BASIS_POINTS / 2)
                .ok_or(EconomyError::ArithmeticOverflow)?
                / BASIS_POINTS;
            price = Money(i64::try_from(rounded).map_err(|_| EconomyError::ArithmeticOverflow)?);
        }
        Ok(price.max(self.minimum_legal_price))
    }
}
