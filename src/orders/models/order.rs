use chrono::{DateTime, Utc};
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};

use crate::common::{Instrument, InstrumentType, open_enum};

open_enum! {
    OrderSide {
        Buy = "BUY",
        Sell = "SELL",
    }
}

open_enum! {
    OrderType {
        Market = "MARKET",
        Limit = "LIMIT",
        Stop = "STOP",
        StopLimit = "STOP_LIMIT",
        MarketOnClose = "MARKET_ON_CLOSE",
        LimitOnClose = "LIMIT_ON_CLOSE",
        TrailingStop = "TRAILING_STOP",
        TrailingStopLimit = "TRAILING_STOP_LIMIT",
    }
}

open_enum! {
    OrderStatus {
        New = "NEW",
        PartiallyFilled = "PARTIALLY_FILLED",
        Cancelled = "CANCELLED",
        QueuedCancelled = "QUEUED_CANCELLED",
        Filled = "FILLED",
        Rejected = "REJECTED",
        PendingReplace = "PENDING_REPLACE",
        PendingCancel = "PENDING_CANCEL",
        Expired = "EXPIRED",
        Replaced = "REPLACED",
    }
}

open_enum! {
    /// How long an order stays open.
    TimeInForce {
        Day = "DAY",
        GoodTillDate = "GTD",
    }
}

open_enum! {
    /// Whether an order opens a new position or closes an existing one.
    OpenCloseIndicator {
        Open = "OPEN",
        Close = "CLOSE",
    }
}

open_enum! {
    /// The hours a stock order may trade in.
    MarketSession {
        Core = "CORE",
        Extended = "EXTENDED",
        TwentyFourHours = "TWENTY_FOUR_HOURS",
    }
}

open_enum! {
    /// The hours an existing order was placed for. Public uses different words
    /// here than in [`MarketSession`].
    OrderMarketSession {
        Regular = "REGULAR",
        RestOfDay = "REST_OF_DAY",
        TwentyFourHours = "TWENTY_FOUR_HOURS",
    }
}

open_enum! {
    TrailingStopType {
        Amount = "AMOUNT",
        Percentage = "PERCENTAGE",
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct OrderExpiration {
    pub time_in_force: Option<TimeInForce>,
    pub expiration_time: Option<DateTime<Utc>>,
}

/// One part of an order that trades several things together.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct OrderLeg {
    pub instrument: Instrument,
    pub side: OrderSide,
    pub open_close_indicator: Option<OpenCloseIndicator>,
    pub ratio_quantity: Option<Decimal>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct TrailingStop {
    #[serde(rename = "type")]
    pub stop_type: Option<TrailingStopType>,
    /// Dollars, or a fraction for a percentage: `0.05` is 5%.
    pub value: Option<Decimal>,
    pub limit_offset: Option<Decimal>,
}

/// An existing order.
///
/// The last five fields are only filled in by `get_order` and `search_orders`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct Order {
    pub order_id: String,
    /// Shared by every order in a bracket: the ID of its first order.
    pub bracket_id: Option<String>,
    pub instrument: Instrument,
    pub created_at: Option<DateTime<Utc>>,
    #[serde(rename = "type")]
    pub order_type: OrderType,
    pub side: OrderSide,
    pub status: OrderStatus,
    pub quantity: Option<Decimal>,
    /// The dollar amount, for orders placed by amount instead of quantity.
    pub notional_value: Option<Decimal>,
    pub expiration: Option<OrderExpiration>,
    pub limit_price: Option<Decimal>,
    pub stop_price: Option<Decimal>,
    pub trailing_stop: Option<TrailingStop>,
    /// The best price a trailing stop has followed so far.
    pub high_watermark: Option<Decimal>,
    pub closed_at: Option<DateTime<Utc>>,
    pub open_close_indicator: Option<OpenCloseIndicator>,
    pub filled_quantity: Option<Decimal>,
    pub average_price: Option<Decimal>,
    pub legs: Option<Vec<OrderLeg>>,
    pub reject_reason: Option<String>,
    pub equity_market_session: Option<OrderMarketSession>,
    pub filled_at: Option<DateTime<Utc>>,
    pub replaced_at: Option<DateTime<Utc>>,
    pub last_modified: Option<DateTime<Utc>>,
    pub trades: Option<Vec<Trade>>,
}

/// One purchase or sale that filled part of an order.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct Trade {
    pub instrument: Instrument,
    pub quantity: Option<Decimal>,
    pub price: Option<Decimal>,
    pub side: Option<OrderSide>,
    pub trade_id: Option<String>,
    pub timestamp: Option<DateTime<Utc>>,
    /// The exchange, such as `XNAS`.
    pub market_identification_code: Option<String>,
}

impl OrderStatus {
    /// Whether the order is over and can't fill any further.
    pub fn is_final(&self) -> bool {
        matches!(
            self,
            Self::Filled | Self::Cancelled | Self::Rejected | Self::Expired | Self::Replaced
        )
    }
}

/// Which orders to search for. Public only looks back 30 days and returns at
/// most 500 orders.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct OrderFilter {
    pub status: Option<OrderStatus>,
    pub created_after: Option<DateTime<Utc>>,
    pub created_before: Option<DateTime<Utc>>,
    pub instruments: Vec<Instrument>,
    pub side: Option<OrderSide>,
    pub open_close_indicator: Option<OpenCloseIndicator>,
    pub security_type: Option<InstrumentType>,
}
