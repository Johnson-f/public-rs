use chrono::{DateTime, Utc};
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};

use crate::{
    account::AccountType,
    common::{InstrumentType, open_enum},
    orders::Order,
};

open_enum! {
    AssetType {
        Cash = "CASH",
        JikoAccount = "JIKO_ACCOUNT",
        Stock = "STOCK",
        OptionsLong = "OPTIONS_LONG",
        OptionsShort = "OPTIONS_SHORT",
        Bonds = "BONDS",
        Crypto = "CRYPTO",
    }
}

open_enum! {
    /// Whether an option in a strategy is owned or was sold.
    PositionType {
        Long = "LONG",
        Short = "SHORT",
    }
}

/// Everything in one account at one moment.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct Portfolio {
    pub account_id: String,
    pub account_type: AccountType,
    pub buying_power: BuyingPower,
    /// The account's value, split by kind of asset.
    pub equity: Vec<PortfolioEquity>,
    pub positions: Vec<Position>,
    pub orders: Vec<Order>,
    /// `None` when Public doesn't support strategies for this account.
    pub strategies: Option<Vec<Strategy>>,
    pub cash: Option<Decimal>,
    pub total_account_value: Option<Decimal>,
    pub available_to_withdraw: Option<AvailableToWithdraw>,
}

/// How much the account can spend.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct BuyingPower {
    /// Without borrowing.
    pub cash_only_buying_power: Decimal,
    pub buying_power: Decimal,
    pub options_buying_power: Decimal,
    pub day_trade_buying_power: Option<Decimal>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct AvailableToWithdraw {
    /// Without borrowing.
    pub cash_only_available_to_withdraw: Decimal,
    pub available_to_withdraw: Decimal,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct PortfolioEquity {
    #[serde(rename = "type")]
    pub asset_type: AssetType,
    pub value: Decimal,
    pub percentage_of_portfolio: Option<Decimal>,
}

/// Something the account holds.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct Position {
    pub instrument: PositionInstrument,
    pub quantity: Decimal,
    pub opened_at: Option<DateTime<Utc>>,
    pub current_value: Option<Decimal>,
    pub percent_of_portfolio: Option<Decimal>,
    pub last_price: Option<LastPrice>,
    pub instrument_gain: Option<Gain>,
    pub position_daily_gain: Option<Gain>,
    pub cost_basis: Option<CostBasis>,
    /// The strategies this position is part of.
    #[serde(default)]
    pub strategy_ids: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct PositionInstrument {
    pub symbol: String,
    pub name: String,
    #[serde(rename = "type")]
    pub instrument_type: InstrumentType,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct LastPrice {
    pub last_price: Option<Decimal>,
    pub timestamp: Option<DateTime<Utc>>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct Gain {
    pub gain_value: Option<Decimal>,
    pub gain_percentage: Option<Decimal>,
    pub timestamp: Option<DateTime<Utc>>,
}

/// What was paid for a position, and how it has done since.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct CostBasis {
    pub total_cost: Option<Decimal>,
    pub unit_cost: Option<Decimal>,
    pub gain_value: Option<Decimal>,
    pub gain_percentage: Option<Decimal>,
    pub last_update: Option<DateTime<Utc>>,
}

/// Several options held together, such as a spread.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct Strategy {
    pub strategy_id: String,
    pub display_name: String,
    pub quantity: Decimal,
    pub current_value: Option<Decimal>,
    pub percent_of_portfolio: Option<Decimal>,
    pub last_price: Option<LastPrice>,
    pub position_daily_gain: Option<Gain>,
    pub cost_basis: Option<CostBasis>,
    pub option_legs: Vec<StrategyLeg>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct StrategyLeg {
    pub symbol: String,
    pub position_type: PositionType,
    pub ratio_quantity: Decimal,
}
