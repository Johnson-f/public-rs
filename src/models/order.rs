use chrono::{DateTime, Utc};
use rust_decimal::Decimal;
use serde::Deserialize;

use super::common::{Instrument, open_enum};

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
    TrailingStopType {
        Amount = "AMOUNT",
        Percentage = "PERCENTAGE",
    }
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct OrderExpiration {
    pub time_in_force: TimeInForce,
    pub expiration_time: Option<DateTime<Utc>>,
}

/// One part of an order that trades several things together.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct OrderLeg {
    pub instrument: Instrument,
    pub side: OrderSide,
    pub open_close_indicator: Option<OpenCloseIndicator>,
    pub ratio_quantity: Option<Decimal>,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct TrailingStop {
    #[serde(rename = "type")]
    pub stop_type: Option<TrailingStopType>,
    /// Dollars, or a fraction for a percentage: `0.05` is 5%.
    pub value: Option<Decimal>,
    pub limit_offset: Option<Decimal>,
}

/// An existing order. This crate can read orders but not place them.
#[derive(Debug, Clone, PartialEq, Deserialize)]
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
}
