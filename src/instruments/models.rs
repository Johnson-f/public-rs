use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};

use crate::common::{Instrument, InstrumentType, open_enum};

open_enum! {
    TradingPermission {
        BuyAndSell = "BUY_AND_SELL",
        LiquidationOnly = "LIQUIDATION_ONLY",
        Disabled = "DISABLED",
    }
}

open_enum! {
    /// Whether shares can be borrowed to sell short.
    ShortingAvailability {
        NotShortable = "NOT_SHORTABLE",
        EasyToBorrow = "EASY_TO_BORROW",
        HardToBorrow = "HARD_TO_BORROW",
    }
}

/// What you can do with an instrument.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct InstrumentInfo {
    pub instrument: Instrument,
    pub trading: TradingPermission,
    pub fractional_trading: TradingPermission,
    pub option_trading: TradingPermission,
    pub option_spread_trading: TradingPermission,
    pub instrument_details: Option<InstrumentDetails>,
    pub shorting_availability: Option<ShortingAvailability>,
    pub hard_to_borrow_percentage_rate: Option<Decimal>,
    pub option_contract_price_increments: Option<OptionPriceIncrements>,
    pub exchange_name: Option<String>,
}

/// Extra facts about coins and bonds.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct InstrumentDetails {
    pub payload_type: String,
    /// Decimal places allowed in a coin quantity.
    pub crypto_quantity_precision: Option<i64>,
    /// Decimal places allowed in a coin price.
    pub crypto_price_precision: Option<i64>,
    pub tradable_in_new_york: Option<bool>,
    pub has_outstanding: Option<bool>,
}

/// The smallest price steps for options.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct OptionPriceIncrements {
    pub increment_below_3: Option<Decimal>,
    pub increment_above_3: Option<Decimal>,
}

/// Which instruments to list. An empty list means no limit.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct InstrumentFilter {
    pub types: Vec<InstrumentType>,
    pub trading: Vec<TradingPermission>,
    pub fractional_trading: Vec<TradingPermission>,
    pub option_trading: Vec<TradingPermission>,
    pub option_spread_trading: Vec<TradingPermission>,
}
