use serde::{Deserialize, Serialize};

macro_rules! open_enum {
    ($(#[$meta:meta])* $name:ident { $($variant:ident = $word:literal,)+ }) => {
        $(#[$meta])*
        #[derive(Debug, Clone, PartialEq, Eq, Hash)]
        #[non_exhaustive]
        pub enum $name {
            $($variant,)+
            /// A word this crate doesn't know yet, exactly as Public sent it.
            Other(String),
        }

        impl $name {
            /// The word Public uses.
            pub fn as_str(&self) -> &str {
                match self {
                    $(Self::$variant => $word,)+
                    Self::Other(word) => word,
                }
            }
        }

        impl From<String> for $name {
            fn from(word: String) -> Self {
                match word.as_str() {
                    $($word => Self::$variant,)+
                    _ => Self::Other(word),
                }
            }
        }

        impl std::fmt::Display for $name {
            fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                f.pad(self.as_str())
            }
        }

        impl serde::Serialize for $name {
            fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
                serializer.serialize_str(self.as_str())
            }
        }

        impl<'de> serde::Deserialize<'de> for $name {
            fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
                <String as serde::Deserialize>::deserialize(deserializer).map(Self::from)
            }
        }
    };
}
pub(crate) use open_enum;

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
