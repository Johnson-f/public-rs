use crate::{
    common::invalid,
    error::Result,
    options::{OptionSymbol, OptionType},
    orders::{
        OpenCloseIndicator, OrderSide,
        multi_leg::{Leg, MultiLegOrder},
    },
};

use chrono::NaiveDate;
use rust_decimal::Decimal;

/// Two options of the same kind and date, one bought and one sold. "Credit"
/// means you are paid at the start; "debit" means you pay.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SpreadKind {
    /// Gains if the price stays below the option you sell.
    CallCredit,
    /// Gains if the price rises.
    CallDebit,
    /// Gains if the price stays above the option you sell.
    PutCredit,
    /// Gains if the price falls.
    PutDebit,
}

impl SpreadKind {
    fn option_type(self) -> OptionType {
        match self {
            Self::CallCredit | Self::CallDebit => OptionType::Call,
            Self::PutCredit | Self::PutDebit => OptionType::Put,
        }
    }

    fn is_credit(self) -> bool {
        matches!(self, Self::CallCredit | Self::PutCredit)
    }

    fn check_strikes(self, sell: Decimal, buy: Decimal) -> Result<()> {
        let (ordered, rule) = match self {
            Self::CallCredit | Self::PutDebit => (sell < buy, "below"),
            Self::CallDebit | Self::PutCredit => (sell > buy, "above"),
        };
        if ordered {
            return Ok(());
        }
        invalid(format!(
            "for this spread, the strike you sell ({sell}) must be {rule} the one you buy ({buy})"
        ))
    }
}

impl MultiLegOrder {
    /// Builds a spread from two option symbols, usually taken from
    /// `get_option_chain`.
    ///
    /// `price` is always positive: the least you'll accept for a credit
    /// spread, or the most you'll pay for a debit spread.
    pub fn spread(
        kind: SpreadKind,
        sell_symbol: &str,
        buy_symbol: &str,
        quantity: u32,
        price: Decimal,
    ) -> Result<Self> {
        let sell: OptionSymbol = sell_symbol.parse()?;
        let buy: OptionSymbol = buy_symbol.parse()?;
        if sell.root != buy.root {
            return invalid("both options must be for the same stock");
        }
        if sell.expiration != buy.expiration {
            return invalid("both options must expire on the same date");
        }
        let expected = kind.option_type();
        if sell.option_type != expected || buy.option_type != expected {
            return invalid(format!("both options must be {expected}s for this spread"));
        }
        build(kind, &sell, &buy, quantity, price)
    }

    /// Builds a spread from two strike prices.
    pub fn spread_from_strikes(
        kind: SpreadKind,
        symbol: &str,
        expiration: NaiveDate,
        sell_strike: Decimal,
        buy_strike: Decimal,
        quantity: u32,
        price: Decimal,
    ) -> Result<Self> {
        let option = |strike| OptionSymbol::new(symbol, expiration, kind.option_type(), strike);
        let sell = option(sell_strike)?;
        let buy = option(buy_strike)?;
        let mut order = build(kind, &sell, &buy, quantity, price)?;
        if !kind.is_credit() {
            order.legs.reverse();
        }
        Ok(order)
    }
}

fn build(
    kind: SpreadKind,
    sell: &OptionSymbol,
    buy: &OptionSymbol,
    quantity: u32,
    price: Decimal,
) -> Result<MultiLegOrder> {
    if price <= Decimal::ZERO {
        return invalid("the price must be above zero; the sign is handled for you");
    }
    kind.check_strikes(sell.strike, buy.strike)?;
    let leg = |option: &OptionSymbol, side| {
        Leg::option(option.to_string(), side, OpenCloseIndicator::Open, 1)
    };
    let legs = vec![leg(sell, OrderSide::Sell), leg(buy, OrderSide::Buy)];
    let signed_price = if kind.is_credit() { -price } else { price };
    Ok(MultiLegOrder::new(legs, quantity, signed_price))
}
