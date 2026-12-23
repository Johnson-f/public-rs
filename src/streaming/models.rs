use chrono::{DateTime, Utc};
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};

use crate::{
    common::{Instrument, open_enum},
    orders::{
        MarketSession, OpenCloseIndicator, OrderExpiration, OrderLeg, OrderSide, OrderStatus,
        OrderType, TrailingStop,
    },
};

open_enum! {
    /// Which kinds of live update to get.
    StreamChannel {
        Order = "order",
        Trade = "trade",
    }
}

open_enum! {
    /// `Cancelled` means the trade was taken back, as if it never happened.
    TradeStatus {
        New = "NEW",
        Cancelled = "CANCELLED",
    }
}

/// The whole order after a change, as sent by live updates.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct LiveOrder {
    pub order_id: String,
    pub account_number: String,
    /// Goes up with every change.
    pub version: i64,
    pub instrument: Instrument,
    #[serde(rename = "type")]
    pub order_type: OrderType,
    pub side: OrderSide,
    pub status: OrderStatus,
    pub quantity: Option<Decimal>,
    pub notional_value: Option<Decimal>,
    pub expiration: Option<OrderExpiration>,
    pub limit_price: Option<Decimal>,
    pub stop_price: Option<Decimal>,
    pub trailing_stop: Option<TrailingStop>,
    pub high_watermark: Option<Decimal>,
    pub session: Option<MarketSession>,
    pub open_close_indicator: Option<OpenCloseIndicator>,
    pub filled_quantity: Option<Decimal>,
    pub average_price: Option<Decimal>,
    pub fees: Option<Decimal>,
    pub commission: Option<Decimal>,
    pub rebate: Option<Decimal>,
    pub legs: Option<Vec<OrderLeg>>,
    pub bracket_id: Option<String>,
    pub reject_reason: Option<String>,
    /// `false` while the order waits for another one to fill first.
    pub effective: Option<bool>,
    pub editable: Option<bool>,
    pub cancellable: Option<bool>,
    pub created_at: Option<DateTime<Utc>>,
    pub last_modified: Option<DateTime<Utc>>,
    pub edited_at: Option<DateTime<Utc>>,
}

/// One purchase or sale, as sent by live updates.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct LiveTrade {
    pub trade_id: String,
    pub order_id: Option<String>,
    /// The trade this one corrects.
    pub original_trade_id: Option<String>,
    pub account_number: String,
    pub status: TradeStatus,
    pub instrument: Instrument,
    pub quantity: Decimal,
    pub price: Decimal,
    pub side: OrderSide,
    pub timestamp: DateTime<Utc>,
    pub market_identification_code: Option<String>,
    pub fees: Option<Decimal>,
    pub commission: Option<Decimal>,
    pub rebate: Option<Decimal>,
}
