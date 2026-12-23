use chrono::{DateTime, Utc};
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};

use crate::common::{Instrument, open_enum};

open_enum! {
    /// Whether Public found a price.
    QuoteOutcome {
        Success = "SUCCESS",
        Unknown = "UNKNOWN",
    }
}

/// Current prices. A price Public doesn't have is `None`, never zero.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct Quote {
    pub instrument: Instrument,
    pub outcome: QuoteOutcome,
    /// The most recent trade.
    pub last: Option<Decimal>,
    pub last_timestamp: Option<DateTime<Utc>>,
    /// The most a buyer is offering.
    pub bid: Option<Decimal>,
    pub bid_size: Option<Decimal>,
    pub bid_timestamp: Option<DateTime<Utc>>,
    /// The least a seller will accept.
    pub ask: Option<Decimal>,
    pub ask_size: Option<Decimal>,
    pub ask_timestamp: Option<DateTime<Utc>>,
    pub volume: Option<Decimal>,
    pub open_interest: Option<Decimal>,
    pub previous_close: Option<Decimal>,
    pub one_day_change: Option<OneDayChange>,
    pub option_details: Option<OptionDetails>,
    pub bond_details: Option<BondDetails>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct OneDayChange {
    pub change: Option<Decimal>,
    pub percent_change: Option<Decimal>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct OptionDetails {
    pub greeks: Option<Greeks>,
    pub strike_price: Decimal,
    /// Halfway between bid and ask.
    pub mid_price: Option<Decimal>,
}

/// How an option's price is expected to react to changes.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct Greeks {
    pub delta: Option<Decimal>,
    pub gamma: Option<Decimal>,
    pub theta: Option<Decimal>,
    pub vega: Option<Decimal>,
    pub rho: Option<Decimal>,
    pub implied_volatility: Option<Decimal>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct BondDetails {
    pub ask_min_size: Option<Decimal>,
    pub bid_min_size: Option<Decimal>,
    pub ask_markup: Option<Decimal>,
    pub bid_markup: Option<Decimal>,
    pub suggested_buy_price: Option<Decimal>,
    pub suggested_sell_price: Option<Decimal>,
    pub min_buy_amount: Option<Decimal>,
    pub min_buy_increment_amount: Option<Decimal>,
}
