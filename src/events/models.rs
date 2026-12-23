use chrono::{DateTime, Utc};
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};

use crate::{common::open_enum, instruments::TradingPermission};

open_enum! {
    EventSort {
        Volume = "VOLUME",
        Expiration = "EXPIRATION",
        RecentlyAdded = "RECENTLY_ADDED",
    }
}

open_enum! {
    /// How often an event repeats.
    EventFrequency {
        All = "ALL",
        Once = "ONCE",
        FifteenMinutes = "FIFTEEN_MINUTES",
        OneHour = "ONE_HOUR",
        OneDay = "ONE_DAY",
        OneWeek = "ONE_WEEK",
        OneMonth = "ONE_MONTH",
        OneYear = "ONE_YEAR",
    }
}

open_enum! {
    EventExchange {
        Unspecified = "EXCHANGE_UNSPECIFIED",
        Emulator = "EMULATOR",
        Kalshi = "KALSHI",
        Pmus = "PMUS",
        Cdna = "CDNA",
    }
}

open_enum! {
    OutcomeState {
        Unspecified = "STATE_UNSPECIFIED",
        New = "STATE_NEW",
        Open = "STATE_OPEN",
        Halted = "STATE_HALTED",
        Closed = "STATE_CLOSED",
        Settled = "STATE_SETTLED",
    }
}

open_enum! {
    SettledOutcome {
        Unspecified = "SETTLED_OUTCOME_UNSPECIFIED",
        Yes = "SETTLED_OUTCOME_YES",
        No = "SETTLED_OUTCOME_NO",
        Neither = "SETTLED_OUTCOME_OTHER",
    }
}

open_enum! {
    ContractSide {
        Yes = "YES",
        No = "NO",
    }
}

open_enum! {
    EventChartPeriod {
        Day = "DAY",
        Week = "WEEK",
        Month = "MONTH",
        All = "ALL",
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct EventCategory {
    pub category: String,
    #[serde(default)]
    pub subcategories: Vec<String>,
    pub event_frequency: Option<EventCategoryFrequencies>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct EventCategoryFrequencies {
    pub show: Option<bool>,
    #[serde(default)]
    pub frequencies: Vec<EventFrequency>,
}

/// One page of events, up to 100.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct EventPage {
    #[serde(default)]
    pub content: Vec<EventSummary>,
    /// Put this in [`EventFilter::next_token`] to get the next page.
    pub next_token: Option<String>,
}

/// Something you can bet on, without its prices.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct EventSummary {
    pub event_symbol: String,
    pub title: Option<String>,
    pub volume: Option<Decimal>,
    pub resolution_time: Option<DateTime<Utc>>,
    pub resolved: Option<bool>,
    pub halted: Option<bool>,
    pub category: Option<String>,
    #[serde(default)]
    pub subcategories: Vec<String>,
    #[serde(default)]
    pub symbols: Vec<String>,
}

/// An event with its outcomes and prices.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct EventDetails {
    pub event_symbol: String,
    pub exchange: Option<EventExchange>,
    pub resolved: Option<bool>,
    pub halted: Option<bool>,
    pub title: Option<String>,
    pub category: Option<String>,
    pub volume: Option<Decimal>,
    #[serde(default)]
    pub subcategories: Vec<String>,
    pub cftc_contract: Option<CftcContract>,
    pub outcome_count: Option<i64>,
    #[serde(default)]
    pub outcomes: Vec<EventOutcome>,
}

/// One possible result, with a YES and a NO contract.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct EventOutcome {
    pub outcome_id: String,
    pub title: Option<String>,
    pub rules: Option<String>,
    pub volume: Option<Decimal>,
    pub state: Option<OutcomeState>,
    pub timeline: Option<EventTimeline>,
    pub settled_outcome: Option<SettledOutcome>,
    pub trading: Option<TradingPermission>,
    #[serde(default)]
    pub contracts: Vec<EventContract>,
    pub floor_strike: Option<Decimal>,
}

/// A YES or NO contract. Prices run from 0 to 1 dollar.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct EventContract {
    pub symbol: String,
    pub predicted_outcome: Option<ContractSide>,
    pub bid: Option<Decimal>,
    pub ask: Option<Decimal>,
    pub last: Option<Decimal>,
    pub open_interest: Option<Decimal>,
    pub daily_gain_value: Option<Decimal>,
    pub daily_gain_percentage: Option<Decimal>,
    pub probability: Option<Decimal>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct EventTimeline {
    pub open_time: Option<DateTime<Utc>>,
    pub close_time: Option<DateTime<Utc>>,
    pub expected_expiration_time: Option<DateTime<Utc>>,
    pub latest_expiration_time: Option<DateTime<Utc>>,
    pub settlement_time: Option<DateTime<Utc>>,
    pub settlement_delay_seconds: Option<i64>,
}

/// The official terms.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct CftcContract {
    pub contract_terms_url: Option<String>,
    #[serde(default)]
    pub prohibitions: Vec<String>,
    #[serde(default)]
    pub resolution_sources: Vec<ResolutionSource>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct ResolutionSource {
    pub name: Option<String>,
    pub url: Option<String>,
}

/// Which events to list.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct EventFilter {
    /// Most traded first when empty.
    pub sort: Option<EventSort>,
    pub category: Option<String>,
    pub subcategory: Option<String>,
    pub next_token: Option<String>,
    pub display_resolved_events: Option<bool>,
    pub created_within_days: Option<u32>,
    pub event_symbols: Vec<String>,
    pub frequencies: Vec<EventFrequency>,
    pub resolution_time_start: Option<DateTime<Utc>>,
    pub resolution_time_end: Option<DateTime<Utc>>,
}

impl EventSummary {
    /// The repeating series this event belongs to, such as `KXBTC15M`.
    pub fn series(&self) -> Option<&str> {
        series_of(&self.event_symbol)
    }
}

impl EventDetails {
    /// The repeating series this event belongs to, such as `KXBTC15M`.
    pub fn series(&self) -> Option<&str> {
        series_of(&self.event_symbol)
    }

    /// The outcome, when there is exactly one.
    pub fn only_outcome(&self) -> Option<&EventOutcome> {
        match self.outcomes.as_slice() {
            [outcome] => Some(outcome),
            _ => None,
        }
    }
}

impl EventOutcome {
    pub fn yes(&self) -> Option<&EventContract> {
        self.contract(&ContractSide::Yes)
    }

    pub fn no(&self) -> Option<&EventContract> {
        self.contract(&ContractSide::No)
    }

    fn contract(&self, side: &ContractSide) -> Option<&EventContract> {
        self.contracts
            .iter()
            .find(|contract| contract.predicted_outcome.as_ref() == Some(side))
    }

    /// When trading closes.
    pub fn close_time(&self) -> Option<DateTime<Utc>> {
        self.timeline.as_ref()?.close_time
    }

    /// How long until trading closes; zero once it has.
    pub fn time_left(&self) -> Option<std::time::Duration> {
        let left = self.close_time()? - Utc::now();
        Some(left.to_std().unwrap_or_default())
    }

    /// Whether you can buy and sell right now. An outcome can still say it is
    /// open after its closing time, so this checks the time too.
    pub fn is_tradable(&self) -> bool {
        self.state == Some(OutcomeState::Open)
            && self.trading == Some(TradingPermission::BuyAndSell)
            && self.time_left().is_none_or(|left| !left.is_zero())
    }

    pub fn is_settled(&self) -> bool {
        self.state == Some(OutcomeState::Settled)
    }

    /// The contract that paid out, once settled as YES or NO.
    pub fn winner(&self) -> Option<&EventContract> {
        match self.settled_outcome {
            Some(SettledOutcome::Yes) => self.yes(),
            Some(SettledOutcome::No) => self.no(),
            _ => None,
        }
    }

    /// Whether the contract with this symbol paid out, once known.
    pub fn won(&self, contract_symbol: &str) -> Option<bool> {
        self.winner()
            .map(|winner| winner.symbol == contract_symbol.trim())
    }
}

/// `KALSHI.KXBTC15M-26OCT161345` belongs to `KXBTC15M`.
fn series_of(event_symbol: &str) -> Option<&str> {
    let (exchange, rest) = event_symbol.split_once('.')?;
    let (series, suffix) = rest.split_once('-')?;
    let is_name = |text: &str| {
        !text.is_empty() && !text.contains(|c: char| c == '.' || c == '-' || c.is_whitespace())
    };
    let suffix_ok = !suffix.is_empty() && !suffix.contains(char::is_whitespace);
    (is_name(exchange) && is_name(series) && suffix_ok).then_some(series)
}

#[cfg(test)]
mod tests {
    use super::series_of;

    #[test]
    fn series_comes_from_a_full_event_symbol() {
        assert_eq!(series_of("KALSHI.KXBTC15M-26OCT161345"), Some("KXBTC15M"));
        assert_eq!(series_of("KALSHI.KXBTC15M-26OCT-45.Y"), Some("KXBTC15M"));
        for bad in [
            "",
            "KXBTC15M-26OCT-45",
            "KALSHI.KXBTC15M",
            "KALSHI.KXBTC15M-",
            "A B.C-D",
        ] {
            assert_eq!(series_of(bad), None, "{bad}");
        }
    }
}
