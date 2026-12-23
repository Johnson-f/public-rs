use chrono::{DateTime, NaiveDate, Utc};
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};

use crate::{
    common::open_enum,
    orders::{OpenCloseIndicator, OrderSide, UptickRule},
    quote::{Greeks, Quote},
};

open_enum! {
    OptionType {
        Call = "CALL",
        Put = "PUT",
    }
}

open_enum! {
    /// Whether a strategy costs money or pays you.
    DebitCredit {
        Debit = "DEBIT",
        Credit = "CREDIT",
        Undecided = "UNDECIDED",
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct OptionExpirations {
    pub base_symbol: String,
    pub expirations: Vec<NaiveDate>,
}

/// Every option for one expiration date.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct OptionChain {
    pub base_symbol: String,
    pub calls: Vec<Quote>,
    pub puts: Vec<Quote>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct OptionGreeks {
    pub symbol: String,
    pub greeks: Option<Greeks>,
}

/// The combined price of several options.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct StrategyQuote {
    pub debit_credit: Option<DebitCredit>,
    pub strategy_legs: Vec<StrategyQuoteLeg>,
    pub equity_quote: Option<StrategyQuoteLeg>,
    pub price: Decimal,
    pub bid: Decimal,
    pub ask: Decimal,
    pub mark: Option<Decimal>,
    pub strategy_name: String,
    pub expiration_date: Option<NaiveDate>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct StrategyQuoteLeg {
    pub instrument: StrategyQuoteInstrument,
    pub side: OrderSide,
    pub open_close_indicator: Option<OpenCloseIndicator>,
    pub ratio_quantity: Decimal,
    pub quote: Option<SignedQuote>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct StrategyQuoteInstrument {
    pub symbol: String,
    pub base_symbol: Option<String>,
    #[serde(rename = "type")]
    pub option_type: Option<OptionType>,
    pub strike_price: Option<Decimal>,
    pub expiration_date: Option<NaiveDate>,
}

/// A price with Public's signature.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct SignedQuote {
    pub symbol: String,
    pub last: Option<Decimal>,
    pub bid: Option<Decimal>,
    pub bid_size: Option<Decimal>,
    pub ask: Option<Decimal>,
    pub ask_size: Option<Decimal>,
    pub timestamp: DateTime<Utc>,
    pub signature: String,
    pub collar_percentage: Option<Decimal>,
    pub buy_collar: Option<Decimal>,
    pub sell_collar: Option<Decimal>,
    pub open_interest: Option<Decimal>,
    pub bid_collar: Option<Decimal>,
    pub ask_collar: Option<Decimal>,
    pub detail: Option<BondQuoteDetail>,
    pub trading_halted: Option<bool>,
    pub uptick_rule: Option<UptickRule>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct BondQuoteDetail {
    #[serde(rename = "type")]
    pub kind: String,
    pub ask_min_size: Option<Decimal>,
    pub bid_min_size: Option<Decimal>,
    pub ask_markup: Option<Decimal>,
    pub bid_markup: Option<Decimal>,
}
