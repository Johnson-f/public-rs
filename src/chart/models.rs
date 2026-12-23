use chrono::NaiveDate;
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};

use crate::common::{Instrument, open_enum};

open_enum! {
    /// How far back a chart goes.
    BarPeriod {
        Day = "DAY",
        Week = "WEEK",
        Month = "MONTH",
        Quarter = "QUARTER",
        HalfYear = "HALF_YEAR",
        Year = "YEAR",
        FiveYears = "FIVE_YEARS",
        TenYears = "TEN_YEARS",
        All = "ALL",
        YearToDate = "YTD",
        SincePurchase = "SINCE_PURCHASE",
    }
}

open_enum! {
    /// How much time each bar covers.
    BarSize {
        OneMinute = "ONE_MINUTE",
        FiveMinutes = "FIVE_MINUTES",
        TenMinutes = "TEN_MINUTES",
        FifteenMinutes = "FIFTEEN_MINUTES",
        ThirtyMinutes = "THIRTY_MINUTES",
        OneHour = "ONE_HOUR",
        OneDay = "ONE_DAY",
        OneWeek = "ONE_WEEK",
        OneMonth = "ONE_MONTH",
        ThreeMonths = "THREE_MONTHS",
        SixMonths = "SIX_MONTHS",
        OneYear = "ONE_YEAR",
    }
}

open_enum! {
    /// Which hours a one-day stock chart includes.
    TradingSessions {
        RegularHours = "REGULAR_HOURS",
        RegularAndExtendedHours = "REGULAR_AND_EXTENDED_HOURS",
        AllSessions = "ALL_SESSIONS",
    }
}

/// A price chart.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct Bars {
    pub symbol: String,
    pub period: String,
    pub total_expected_bars: i64,
    pub previous_close_price: Option<Decimal>,
    pub total_gain_loss: Option<Decimal>,
    pub total_gain_loss_percentage: Option<Decimal>,
    pub pre_market: SessionBars,
    pub regular_market: SessionBars,
    pub after_market: SessionBars,
    pub pre_market_overnight: Option<SessionBars>,
    pub post_market_overnight: Option<SessionBars>,
    pub last_regular_trading_session_close: Option<SessionClose>,
    pub leading_fill: Option<LeadingFill>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct SessionBars {
    pub expected_bars: i64,
    pub bars: Vec<Bar>,
}

/// Prices during one stretch of time.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct Bar {
    /// As Public sent it. It can lack a time zone.
    pub timestamp: String,
    pub open: Decimal,
    pub close: Decimal,
    pub high: Decimal,
    pub low: Decimal,
    pub value: Decimal,
    pub volume: Decimal,
    pub gain_amount: Option<Decimal>,
    pub gain_percentage: Option<Decimal>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct SessionClose {
    pub close: Decimal,
    pub close_date: NaiveDate,
    pub change: Option<Decimal>,
    pub percent_change: Option<Decimal>,
}

/// The flat start of a chart, before the asset first traded.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct LeadingFill {
    pub start_timestamp: String,
    pub end_timestamp: String,
    pub value: Decimal,
    pub count: i64,
    pub included_in_total_expected_bars: bool,
}

/// Charts for several contracts of one event.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct EventCharts {
    pub period: Option<String>,
    #[serde(default)]
    pub charts: Vec<EventChart>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct EventChart {
    pub symbol: String,
    pub previous_close_price: Option<Decimal>,
    pub current_price: Option<Decimal>,
    pub total_gain_loss: Option<Decimal>,
    pub total_gain_loss_percentage: Option<Decimal>,
    #[serde(default)]
    pub bars: Vec<Bar>,
}

/// Which price chart to get.
#[derive(Debug, Clone, PartialEq)]
pub struct BarsRequest {
    pub instrument: Instrument,
    pub period: BarPeriod,
    /// Public picks a size when empty.
    pub bar_size: Option<BarSize>,
    /// Needed for [`BarPeriod::SincePurchase`].
    pub purchase_date: Option<NaiveDate>,
    pub sessions: Option<TradingSessions>,
    /// When the asset first traded, for a better chart of a young asset.
    pub ipo_date: Option<NaiveDate>,
}

impl BarsRequest {
    pub fn new(instrument: Instrument, period: BarPeriod) -> Self {
        Self {
            instrument,
            period,
            bar_size: None,
            purchase_date: None,
            sessions: None,
            ipo_date: None,
        }
    }
}
