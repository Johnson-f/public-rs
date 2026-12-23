use chrono::NaiveDate;
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};

use crate::{common::open_enum, options::OptionType};

open_enum! {
    /// Why a tax lot's numbers may be out of date.
    TaxLotIssueKind {
        PreExistingOpenOrder = "PRE_EXISTING_OPEN_ORDER_ON_SYMBOL",
        CorporateActionUnderway = "CORPORATE_ACTION_UNDERWAY",
        OrderOrTradeToday = "ORDER_OR_TRADE_ON_SYMBOL_TODAY",
        LotAssigned = "LOT_ASSIGNED",
        NotReportedYet = "NOT_REPORTED_YET",
        Aggregate = "AGGREGATE",
    }
}

/// Gains and losses on everything you still hold.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct TaxLotSummary {
    pub as_of: NaiveDate,
    pub lots: Vec<TaxLotGroup>,
    pub short_term: Decimal,
    pub long_term: Decimal,
    /// Gains taxed 60% long-term and 40% short-term, such as index options.
    pub sixty_forty_term: Decimal,
    pub total_profit_loss: Decimal,
}

/// All lots of one symbol, added together.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct TaxLotGroup {
    pub account_number: String,
    pub symbol: String,
    pub cusip: String,
    pub company_name: String,
    pub quantity: Decimal,
    pub cost_basis: Decimal,
    pub unit_cost: Decimal,
    pub current_price: Decimal,
    pub current_value: Decimal,
    pub gain_loss: Decimal,
    pub short_term_gain_loss: Decimal,
    pub long_term_gain_loss: Decimal,
    pub details: Option<TaxLotOption>,
    pub lot_selection_id: Option<String>,
    pub out_of_date_status: Option<TaxLotIssue>,
}

/// Every lot of one symbol.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct TaxLotDetails {
    pub as_of: NaiveDate,
    pub symbol: String,
    pub company_name: String,
    pub lots: Option<Vec<TaxLot>>,
    pub details: Option<TaxLotOption>,
}

/// Shares bought together.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct TaxLot {
    pub quantity: Decimal,
    pub cost_basis: Decimal,
    pub unit_cost: Decimal,
    pub current_price: Decimal,
    pub current_value: Decimal,
    pub gain_loss: Decimal,
    pub open_date: NaiveDate,
    /// `SHORT` or `LONG`.
    pub term: String,
    pub short_term_gain_loss: Decimal,
    pub long_term_gain_loss: Decimal,
    pub wash_sale: Option<bool>,
    pub open_buy_price: Option<Decimal>,
    /// Use this to sell this exact lot. See [`TaxLotChoice`](crate::orders::TaxLotChoice).
    pub lot_selection_id: Option<String>,
    pub out_of_date_status: Option<TaxLotIssue>,
}

/// The option contract a tax lot belongs to.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct TaxLotOption {
    pub payload_type: String,
    pub root_symbol: String,
    pub strike_price: Decimal,
    pub expiration_date: NaiveDate,
    pub option_type: OptionType,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct TaxLotIssue {
    #[serde(rename = "type")]
    pub kind: TaxLotIssueKind,
    pub order: Option<TaxLotIssueOrder>,
    pub description: Option<TaxLotIssueDescription>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct TaxLotIssueOrder {
    pub id: String,
    pub description: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct TaxLotIssueDescription {
    pub header: String,
    pub body: String,
}

/// A CSV file, encoded as base64 text.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct TaxLotFile {
    pub file_name: Option<String>,
    pub base64_data: Option<String>,
}
