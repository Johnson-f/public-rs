use chrono::Utc;
use rust_decimal::Decimal;
use sonic_rs::{Value, json};
use uuid::Uuid;

use crate::{
    common::{Instrument, InstrumentType, invalid},
    error::Result,
    orders::{
        MarketSession, OpenCloseIndicator, OrderSide,
        amounts::{check_expiry, expiry_json, price_text},
        request::Expiry,
    },
};

/// One part of an order that trades several things together.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Leg {
    pub(super) instrument: Instrument,
    side: OrderSide,
    open_close: Option<OpenCloseIndicator>,
    ratio: u32,
}

impl Leg {
    /// `ratio` is how many contracts each unit of the order trades, usually 1.
    pub fn option(
        symbol: impl Into<String>,
        side: OrderSide,
        open_close: OpenCloseIndicator,
        ratio: u32,
    ) -> Self {
        Self {
            instrument: Instrument::option(symbol),
            side,
            open_close: Some(open_close),
            ratio,
        }
    }

    /// `ratio` is how many shares each unit of the order trades, usually 100.
    pub fn equity(symbol: impl Into<String>, side: OrderSide, ratio: u32) -> Self {
        Self {
            instrument: Instrument::equity(symbol),
            side,
            open_close: None,
            ratio,
        }
    }

    fn order_json(&self) -> Value {
        let mut leg = json!({
            "instrument": self.instrument,
            "side": self.side,
            "ratioQuantity": self.ratio,
        });
        self.add_open_close(&mut leg);
        leg
    }

    pub(crate) fn quote_json(&self) -> Value {
        let mut leg = json!({
            "symbol": self.instrument.symbol,
            "side": self.side,
            "ratioQuantity": self.ratio,
        });
        self.add_open_close(&mut leg);
        leg
    }

    fn add_open_close(&self, leg: &mut Value) {
        if let Some(indicator) = &self.open_close {
            leg["openCloseIndicator"] = json!(indicator);
        }
    }
}

/// An order for 2 to 6 things at once, always with a limit price.
///
/// Like [`OrderRequest`](super::OrderRequest), each value has its own ID and
/// can be sent again safely.
#[derive(Debug, Clone, PartialEq)]
#[must_use]
pub struct MultiLegOrder {
    id: Uuid,
    pub(super) legs: Vec<Leg>,
    quantity: u32,
    limit_price: Decimal,
    expiry: Expiry,
    session: Option<MarketSession>,
    use_margin: Option<bool>,
}

impl MultiLegOrder {
    /// `limit_price` is the most you'll pay. To be paid instead, make it
    /// negative: `-2.50` means "pay me at least $2.50".
    /// [`spread`](Self::spread) handles the sign for you.
    pub fn new(legs: Vec<Leg>, quantity: u32, limit_price: Decimal) -> Self {
        Self {
            id: Uuid::new_v4(),
            legs,
            quantity,
            limit_price,
            expiry: Expiry::Day,
            session: None,
            use_margin: None,
        }
    }

    /// The order's ID. Keep it: it finds the order if the connection drops.
    pub fn id(&self) -> Uuid {
        self.id
    }

    pub fn with_id(mut self, id: Uuid) -> Self {
        self.id = id;
        self
    }

    pub fn expiry(mut self, expiry: Expiry) -> Self {
        self.expiry = expiry;
        self
    }

    /// The hours to estimate for. Public accepts this for estimates only, so
    /// placing an order that has it set is refused.
    pub fn estimate_session(mut self, session: MarketSession) -> Self {
        self.session = Some(session);
        self
    }

    /// `false` spends only cash, never borrowed money.
    pub fn use_margin(mut self, use_margin: bool) -> Self {
        self.use_margin = Some(use_margin);
        self
    }

    pub(crate) fn check(&self) -> Result<()> {
        if !(2..=6).contains(&self.legs.len()) {
            return invalid(format!("use 2 to 6 legs, not {}", self.legs.len()));
        }
        let is_equity = |leg: &&Leg| leg.instrument.instrument_type == InstrumentType::Equity;
        if self.legs.iter().filter(is_equity).count() > 1 {
            return invalid("use at most one stock leg");
        }
        if self.quantity == 0 || self.legs.iter().any(|leg| leg.ratio == 0) {
            return invalid("quantities and ratios must be above zero");
        }
        check_expiry(self.expiry, Utc::now())
    }

    pub(crate) fn check_for_placing(&self) -> Result<()> {
        if self.session.is_some() {
            return invalid("Public accepts a market session for multi-leg estimates only");
        }
        self.check()
    }

    fn shared_json(&self) -> Value {
        json!({
            "quantity": self.quantity.to_string(),
            "limitPrice": price_text(self.limit_price),
            "expiration": expiry_json(self.expiry),
            "legs": self.legs.iter().map(Leg::order_json).collect::<Vec<_>>(),
        })
    }

    pub(crate) fn estimate_json(&self, check_account: bool) -> Value {
        let mut body = self.shared_json();
        body["orderType"] = json!("LIMIT");
        if let Some(session) = &self.session {
            body["equityMarketSession"] = json!(session);
        }
        if !check_account {
            body["validateOrder"] = json!(false);
        }
        body
    }

    pub(crate) fn order_json(&self) -> Value {
        let mut body = self.shared_json();
        body["orderId"] = json!(self.id);
        body["type"] = json!("LIMIT");
        if let Some(use_margin) = self.use_margin {
            body["useMargin"] = json!(use_margin);
        }
        body
    }
}
