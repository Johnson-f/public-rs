use chrono::{DateTime, Utc};
use rust_decimal::Decimal;
use sonic_rs::{Value, json};
use uuid::Uuid;

use crate::{
    common::{Instrument, InstrumentType, invalid},
    error::Result,
    orders::{
        MarketSession, OpenCloseIndicator, OrderSide,
        amounts::{
            add_kind, add_size, check_expiry, check_kind, check_price, check_size, expiry_json,
            is_in_cents, price_text,
        },
    },
};

const MOST_TAX_LOTS: usize = 8;

/// How the price is decided.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OrderKind {
    /// Trade now at whatever the price is.
    Market,
    /// Trade only at this price or better.
    Limit { price: Decimal },
    /// Become a market order once the price reaches `stop_price`.
    Stop { stop_price: Decimal },
    /// Become a limit order once the price reaches `stop_price`.
    StopLimit {
        stop_price: Decimal,
        limit_price: Decimal,
    },
    /// Trade in the day's closing auction.
    MarketOnClose,
    /// Trade in the day's closing auction, at this price or better.
    LimitOnClose { price: Decimal },
}

impl OrderKind {
    pub(super) fn name(self) -> &'static str {
        match self {
            Self::Market => "MARKET",
            Self::Limit { .. } => "LIMIT",
            Self::Stop { .. } => "STOP",
            Self::StopLimit { .. } => "STOP_LIMIT",
            Self::MarketOnClose => "MARKET_ON_CLOSE",
            Self::LimitOnClose { .. } => "LIMIT_ON_CLOSE",
        }
    }

    /// The limit price and the stop price.
    pub(super) fn prices(self) -> (Option<Decimal>, Option<Decimal>) {
        match self {
            Self::Market | Self::MarketOnClose => (None, None),
            Self::Limit { price } | Self::LimitOnClose { price } => (Some(price), None),
            Self::Stop { stop_price } => (None, Some(stop_price)),
            Self::StopLimit {
                stop_price,
                limit_price,
            } => (Some(limit_price), Some(stop_price)),
        }
    }
}

/// How much to trade.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OrderSize {
    /// A number of shares, contracts or coins.
    Quantity(Decimal),
    /// A number of dollars.
    Amount(Decimal),
}

/// How long an order stays open.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Expiry {
    /// Until the end of the trading day.
    Day,
    /// Until this moment, at most 90 days away.
    GoodTill(DateTime<Utc>),
}

/// Orders that close the position automatically.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Exits {
    pub kind: ExitsKind,
    /// Sell for a gain at this price.
    pub take_profit: Option<Decimal>,
    /// Sell to limit a loss.
    pub stop_loss: Option<StopLoss>,
}

/// How the automatic exits relate to the first order.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExitsKind {
    /// The first order, followed by its exits.
    Bracket,
    /// Two exits; when one fills, the other is cancelled.
    OneCancelsOther,
    /// The first order triggers one exit.
    OneTriggersOther,
}

impl ExitsKind {
    fn name(self) -> &'static str {
        match self {
            Self::Bracket => "BRACKET",
            Self::OneCancelsOther => "OCO",
            Self::OneTriggersOther => "OTO",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StopLoss {
    pub stop_price: Decimal,
    /// Sell only at this price or better once `stop_price` is reached.
    pub limit_price: Option<Decimal>,
}

/// Shares from one purchase to sell.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TaxLotChoice {
    /// The lot's [`lot_selection_id`](crate::account::TaxLot::lot_selection_id).
    pub tax_lot_id: String,
    pub quantity: Decimal,
}

/// An order for one thing.
///
/// Each value has its own ID, chosen when it is built. Sending the same value
/// twice places one order; building a second value makes a second order.
///
/// ```
/// use public_rs::{Instrument, orders::{OrderKind, OrderRequest, OrderSize}};
///
/// let order = OrderRequest::buy(
///     Instrument::equity("AAPL"),
///     OrderSize::Quantity(1.into()),
///     OrderKind::Limit { price: 250.into() },
/// );
/// println!("Keep this ID: {}", order.id());
/// ```
#[derive(Debug, Clone, PartialEq)]
#[must_use]
pub struct OrderRequest {
    id: Uuid,
    pub(crate) instrument: Instrument,
    pub(crate) side: OrderSide,
    size: OrderSize,
    kind: OrderKind,
    expiry: Expiry,
    pub(crate) open_close: Option<OpenCloseIndicator>,
    pub(crate) session: Option<MarketSession>,
    use_margin: Option<bool>,
    tax_lots: Vec<TaxLotChoice>,
    exits: Option<Exits>,
}

impl OrderRequest {
    pub fn new(instrument: Instrument, side: OrderSide, size: OrderSize, kind: OrderKind) -> Self {
        Self {
            id: Uuid::new_v4(),
            instrument,
            side,
            size,
            kind,
            expiry: Expiry::Day,
            open_close: None,
            session: None,
            use_margin: None,
            tax_lots: Vec::new(),
            exits: None,
        }
    }

    pub fn buy(instrument: Instrument, size: OrderSize, kind: OrderKind) -> Self {
        Self::new(instrument, OrderSide::Buy, size, kind)
    }

    pub fn sell(instrument: Instrument, size: OrderSize, kind: OrderKind) -> Self {
        Self::new(instrument, OrderSide::Sell, size, kind)
    }

    /// The order's ID. Keep it: it finds the order if the connection drops.
    pub fn id(&self) -> Uuid {
        self.id
    }

    /// Uses your own ID instead of a random one.
    pub fn with_id(mut self, id: Uuid) -> Self {
        self.id = id;
        self
    }

    /// How long the order stays open. Default: the trading day.
    pub fn expiry(mut self, expiry: Expiry) -> Self {
        self.expiry = expiry;
        self
    }

    /// Says whether this opens or closes a position. Needed for options.
    pub fn open_close(mut self, indicator: OpenCloseIndicator) -> Self {
        self.open_close = Some(indicator);
        self
    }

    /// The hours a stock order may trade in. Public uses regular hours when unset.
    pub fn session(mut self, session: MarketSession) -> Self {
        self.session = Some(session);
        self
    }

    /// `false` spends only cash, never borrowed money.
    pub fn use_margin(mut self, use_margin: bool) -> Self {
        self.use_margin = Some(use_margin);
        self
    }

    /// Picks which shares to sell, for tax reasons. At most 8 lots.
    pub fn tax_lots(mut self, lots: Vec<TaxLotChoice>) -> Self {
        self.tax_lots = lots;
        self
    }

    /// Adds orders that close the position automatically.
    pub fn exits(mut self, exits: Exits) -> Self {
        self.exits = Some(exits);
        self
    }

    pub(crate) fn check(&self) -> Result<()> {
        if self.instrument.symbol.trim().is_empty() {
            return invalid("the symbol is blank");
        }
        check_size(self.size)?;
        check_kind(self.kind)?;
        check_expiry(self.expiry, Utc::now())?;
        if self.instrument.instrument_type == InstrumentType::EventContract {
            self.check_event_contract()?;
        }
        if self.tax_lots.len() > MOST_TAX_LOTS {
            return invalid(format!("choose at most {MOST_TAX_LOTS} tax lots"));
        }
        match &self.exits {
            Some(exits) => self.check_exits(exits),
            None => Ok(()),
        }
    }

    fn check_event_contract(&self) -> Result<()> {
        let (limit, stop) = self.kind.prices();
        if ![limit, stop].into_iter().flatten().all(is_in_cents) {
            return invalid("event contract prices must be in whole cents");
        }
        match self.size {
            OrderSize::Quantity(quantity) if !is_in_cents(quantity) => {
                invalid("event contract quantities can have at most 2 decimals")
            }
            _ => Ok(()),
        }
    }

    fn check_exits(&self, exits: &Exits) -> Result<()> {
        if exits.take_profit.is_none() && exits.stop_loss.is_none() {
            return invalid("automatic exits need a take_profit or a stop_loss");
        }
        if let Some(price) = exits.take_profit {
            check_price("take-profit price", price)?;
        }
        if let Some(stop_loss) = exits.stop_loss {
            check_price("stop-loss price", stop_loss.stop_price)?;
            if let Some(price) = stop_loss.limit_price {
                check_price("stop-loss limit price", price)?;
            }
        }
        if !matches!(
            self.instrument.instrument_type,
            InstrumentType::Equity | InstrumentType::Option
        ) {
            return invalid("automatic exits only work for stocks and options");
        }
        match self.size {
            OrderSize::Quantity(quantity) if quantity.fract().is_zero() => {}
            _ => return invalid("automatic exits need a whole-number quantity"),
        }
        if !matches!(self.session, None | Some(MarketSession::Core)) {
            return invalid("automatic exits only work in regular hours");
        }
        match (exits.kind, self.kind) {
            (_, OrderKind::Limit { .. }) => Ok(()),
            (ExitsKind::Bracket | ExitsKind::OneTriggersOther, OrderKind::Market) => Ok(()),
            (ExitsKind::OneCancelsOther, _) => {
                invalid("one-cancels-other exits need a limit order")
            }
            _ => invalid("automatic exits need a limit or market order"),
        }
    }

    fn shared_json(&self) -> Value {
        let mut body = json!({
            "instrument": self.instrument,
            "orderSide": self.side,
            "expiration": expiry_json(self.expiry),
        });
        add_kind(&mut body, self.kind);
        add_size(&mut body, self.size, Some(&self.instrument.instrument_type));
        if let Some(indicator) = &self.open_close {
            body["openCloseIndicator"] = json!(indicator);
        }
        if let Some(session) = &self.session {
            body["equityMarketSession"] = json!(session);
        }
        if !self.tax_lots.is_empty() {
            body["taxLotMatchingInstructions"] = self
                .tax_lots
                .iter()
                .map(|lot| json!({ "taxLotId": lot.tax_lot_id, "quantity": lot.quantity.normalize().to_string() }))
                .collect();
        }
        body
    }

    pub(crate) fn estimate_json(&self, check_account: bool) -> Value {
        let mut body = self.shared_json();
        if !check_account {
            body["validateOrder"] = json!(false);
        }
        body
    }

    pub(crate) fn order_json(&self) -> Value {
        let mut body = self.shared_json();
        body["orderId"] = json!(self.id);
        if let Some(use_margin) = self.use_margin {
            body["useMargin"] = json!(use_margin);
        }
        if let Some(exits) = &self.exits {
            body["orderClass"] = json!(exits.kind.name());
            if let Some(price) = exits.take_profit {
                body["takeProfit"] = json!({ "limitPrice": price_text(price) });
            }
            if let Some(stop_loss) = exits.stop_loss {
                body["stopLoss"] = json!({ "stopPrice": price_text(stop_loss.stop_price) });
                if let Some(price) = stop_loss.limit_price {
                    body["stopLoss"]["limitPrice"] = json!(price_text(price));
                }
            }
        }
        body
    }
}
