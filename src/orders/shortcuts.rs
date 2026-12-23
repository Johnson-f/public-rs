use rust_decimal::{Decimal, RoundingStrategy};

use crate::{
    common::{Instrument, InstrumentType, invalid},
    error::{Error, Result},
    events::EventContract,
    orders::{
        OpenCloseIndicator,
        amounts::is_in_cents,
        request::{OrderKind, OrderRequest, OrderSize},
    },
};

impl OrderRequest {
    /// Sells borrowed shares, betting that the price will fall. If it rises
    /// instead, there is no limit to how much you can lose.
    pub fn short(symbol: &str, quantity: Decimal, kind: OrderKind) -> Self {
        Self::sell(
            Instrument::equity(symbol.trim().to_uppercase()),
            OrderSize::Quantity(quantity),
            kind,
        )
        .open_close(OpenCloseIndicator::Open)
    }

    /// Buys a prediction-market contract at its current asking price, rounded
    /// up to a whole cent.
    pub fn buy_event_contract(contract: &EventContract, quantity: Decimal) -> Result<Self> {
        let ask = contract.ask.ok_or_else(|| {
            Error::InvalidInput(format!(
                "{} has no asking price; use buy_event_contract_at",
                contract.symbol
            ))
        })?;
        let price = ask.round_dp_with_strategy(2, RoundingStrategy::ToPositiveInfinity);
        Self::buy_event_contract_at(&contract.symbol, quantity, price)
    }

    /// Buys a prediction-market contract for at most `price`, from $0.01 to
    /// $0.99 in whole cents.
    pub fn buy_event_contract_at(symbol: &str, quantity: Decimal, price: Decimal) -> Result<Self> {
        if price <= Decimal::ZERO || price >= Decimal::ONE || !is_in_cents(price) {
            return invalid(format!(
                "the price must be 0.01 to 0.99 in whole cents, not {price}"
            ));
        }
        let order = Self::buy(
            Instrument::new(symbol.trim(), InstrumentType::EventContract),
            OrderSize::Quantity(quantity),
            OrderKind::Limit { price },
        );
        order.check()?;
        Ok(order)
    }
}
