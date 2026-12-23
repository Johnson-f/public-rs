use chrono::NaiveDate;
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};

use crate::{
    common::{Instrument, open_enum},
    instruments::ShortingAvailability,
    options::OptionType,
    orders::{OpenCloseIndicator, OrderSide},
};

open_enum! {
    /// Whether short selling is limited because the price fell 10% or more.
    UptickRule {
        Triggered = "TRIGGERED",
        NotTriggered = "NOT_TRIGGERED",
    }
}

/// What an order would probably cost. Nothing is bought or sold.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct OrderEstimate {
    pub instrument: Instrument,
    pub cusip: Option<String>,
    pub root_symbol: Option<String>,
    pub root_option_symbol: Option<String>,
    pub estimated_commission: Option<Decimal>,
    pub regulatory_fees: Option<RegulatoryFees>,
    pub estimated_index_option_fee: Option<Decimal>,
    pub estimated_execution_fee: Option<Decimal>,
    pub order_value: Decimal,
    pub estimated_quantity: Option<Decimal>,
    pub estimated_cost: Option<Decimal>,
    pub buying_power_requirement: Option<Decimal>,
    pub estimated_proceeds: Option<Decimal>,
    pub option_details: Option<OptionContract>,
    pub estimated_order_rebate: Option<OptionRebate>,
    pub margin_requirement: Option<MarginRequirement>,
    pub margin_impact: Option<MarginImpact>,
    pub short_selling: Option<ShortSelling>,
    pub price_increment: Option<PriceIncrement>,
}

/// What an order with several parts would probably cost.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct MultiLegEstimate {
    pub base_symbol: String,
    pub strategy_name: Option<String>,
    pub legs: Vec<EstimateLeg>,
    pub estimated_commission: Option<Decimal>,
    pub regulatory_fees: Option<RegulatoryFees>,
    pub estimated_index_option_fee: Option<Decimal>,
    pub order_value: Decimal,
    pub estimated_quantity: Option<Decimal>,
    pub estimated_cost: Option<Decimal>,
    pub buying_power_requirement: Option<Decimal>,
    pub estimated_proceeds: Option<Decimal>,
    pub margin_requirement: Option<MarginRequirement>,
    pub margin_impact: Option<MarginImpact>,
    pub price_increment: Option<PriceIncrement>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct EstimateLeg {
    pub instrument: Instrument,
    pub side: OrderSide,
    pub open_close_indicator: Option<OpenCloseIndicator>,
    pub ratio_quantity: Decimal,
    pub option_details: Option<OptionContract>,
}

/// Fees set by regulators and exchanges.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct RegulatoryFees {
    pub sec_fee: Option<Decimal>,
    pub taf_fee: Option<Decimal>,
    pub orf_fee: Option<Decimal>,
    pub exchange_fee: Option<Decimal>,
    pub occ_fee: Option<Decimal>,
    pub cat_fee: Option<Decimal>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct OptionContract {
    pub base_symbol: String,
    #[serde(rename = "type")]
    pub option_type: OptionType,
    pub strike_price: Decimal,
    pub option_expire_date: NaiveDate,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct OptionRebate {
    pub estimated_option_rebate: Option<Decimal>,
    pub option_rebate_percent: Option<Decimal>,
    pub per_contract_rebate: Option<Decimal>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct MarginRequirement {
    pub long_maintenance_requirement: Option<Decimal>,
    pub long_initial_requirement: Option<Decimal>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct MarginImpact {
    pub margin_usage_impact: Option<String>,
    pub initial_margin_requirement: Option<Decimal>,
}

/// The smallest price steps allowed.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct PriceIncrement {
    pub increment_below_3: Option<Decimal>,
    pub increment_above_3: Option<Decimal>,
    /// The step this order must follow.
    pub current_increment: Option<Decimal>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct ShortSelling {
    pub availability: ShortingAvailability,
    pub uptick_rule: UptickRule,
    pub hard_to_borrow_percentage_rate: Option<Decimal>,
    pub initial_margin_requirement_percentage: Option<Decimal>,
    pub maintenance_margin_requirement_percentage: Option<Decimal>,
    pub max_quantity_for_locate: Option<i64>,
}
