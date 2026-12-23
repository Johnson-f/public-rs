use serde::{Deserialize, Serialize};

use crate::common::open_enum;

open_enum! {
    /// The kind of thing being held, priced or traded.
    InstrumentType {
        Alt = "ALT",
        Bond = "BOND",
        Crypto = "CRYPTO",
        Equity = "EQUITY",
        EventContract = "EVENTCONTRACT",
        Index = "INDEX",
        MultiLeg = "MULTI_LEG_INSTRUMENT",
        Option = "OPTION",
        Treasury = "TREASURY",
    }
}

/// A symbol and what kind of thing it is.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Instrument {
    pub symbol: String,
    #[serde(rename = "type")]
    pub instrument_type: InstrumentType,
}

impl Instrument {
    pub fn new(symbol: impl Into<String>, instrument_type: InstrumentType) -> Self {
        Self {
            symbol: symbol.into(),
            instrument_type,
        }
    }

    /// A stock or fund, such as `AAPL`.
    pub fn equity(symbol: impl Into<String>) -> Self {
        Self::new(symbol, InstrumentType::Equity)
    }

    /// A coin, such as `BTC`.
    pub fn crypto(symbol: impl Into<String>) -> Self {
        Self::new(symbol, InstrumentType::Crypto)
    }

    /// An option contract, such as `AAPL261218C00190000`.
    pub fn option(symbol: impl Into<String>) -> Self {
        Self::new(symbol, InstrumentType::Option)
    }

    /// A market index, such as `SPX`.
    pub fn index(symbol: impl Into<String>) -> Self {
        Self::new(symbol, InstrumentType::Index)
    }
}
