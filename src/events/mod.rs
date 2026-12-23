//! Prediction markets.

mod models;

pub use models::*;

use std::{collections::HashSet, time::Duration};

use chrono::Utc;
use serde::Deserialize;
use sonic_rs::{Value, json};

use crate::{
    client::PublicClient,
    common::{Wait, invalid, required, time_text},
    error::{Error, Result},
    http::Query,
};

const USUAL_EVENT_CHECK: Duration = Duration::from_secs(30);
const USUAL_SETTLEMENT_CHECK: Duration = Duration::from_secs(20);

#[derive(Deserialize)]
struct CategoriesResponse {
    #[serde(default)]
    categories: Vec<EventCategory>,
}

/// An event that repeats, such as the 15-minute Bitcoin market `KXBTC15M`.
#[derive(Debug, Clone, PartialEq)]
pub struct EventSeries {
    pub series: String,
    pub frequency: EventFrequency,
    pub category: Option<String>,
    pub subcategory: Option<String>,
}

impl EventSeries {
    pub fn new(series: impl Into<String>, frequency: EventFrequency) -> Self {
        Self {
            series: series.into(),
            frequency,
            category: None,
            subcategory: None,
        }
    }
}

impl PublicClient {
    /// Lists the categories of prediction-market events.
    pub async fn get_event_categories(&self) -> Result<Vec<EventCategory>> {
        let path = ["userapigateway", "eventcontract", "summary", "categories"];
        let response: CategoriesResponse = self.get(&path).await?;
        Ok(response.categories)
    }

    /// Lists prediction-market events, up to 100 at a time.
    pub async fn get_event_summary(&self, filter: &EventFilter) -> Result<EventPage> {
        let path = ["userapigateway", "eventcontract", "summary"];
        self.post_lookup(&path, filter_json(filter)?).await
    }

    /// Gets an event with all its outcomes and prices.
    pub async fn get_event_details(&self, event_symbol: &str) -> Result<EventDetails> {
        self.event_details(event_symbol, true).await
    }

    /// Gets an event with at most 8 of its outcomes.
    pub async fn get_event_details_short(&self, event_symbol: &str) -> Result<EventDetails> {
        self.event_details(event_symbol, false).await
    }

    async fn event_details(&self, event_symbol: &str, all_outcomes: bool) -> Result<EventDetails> {
        let symbol = required("event symbol", event_symbol)?;
        self.get_with(
            &["userapigateway", "eventcontract", "details", symbol],
            Query::default().one("includeAllOutcomes", Some(all_outcomes)),
        )
        .await
    }

    /// Finds the open event of a series that closes soonest, if there is one.
    pub async fn get_current_event(&self, series: &EventSeries) -> Result<Option<EventSummary>> {
        let name = required("series", &series.series)?.to_uppercase();
        let mut filter = EventFilter {
            sort: Some(EventSort::Expiration),
            category: series.category.clone(),
            subcategory: series.subcategory.clone(),
            display_resolved_events: Some(false),
            frequencies: vec![series.frequency.clone()],
            ..EventFilter::default()
        };
        let mut events = Vec::new();
        let mut seen = HashSet::new();
        loop {
            let page = self.get_event_summary(&filter).await?;
            events.extend(page.content);
            match page.next_token.filter(|token| !token.is_empty()) {
                Some(token) if seen.insert(token.clone()) => filter.next_token = Some(token),
                _ => break,
            }
        }
        let now = Utc::now();
        Ok(events
            .into_iter()
            .filter(|event| event.series() == Some(name.as_str()) && event.resolved != Some(true))
            .filter_map(|event| Some((event.resolution_time.filter(|time| *time > now)?, event)))
            .min_by_key(|(time, _)| *time)
            .map(|(_, event)| event))
    }

    /// Waits until a series has an open event. Checks every 30 seconds unless
    /// you say otherwise.
    pub async fn wait_for_current_event(
        &self,
        series: &EventSeries,
        wait: Wait,
    ) -> Result<EventSummary> {
        let ticker = wait.start(USUAL_EVENT_CHECK);
        loop {
            match ticker.check(self.get_current_event(series)).await {
                Some(Ok(Some(event))) => return Ok(event),
                Some(Ok(None)) => {}
                Some(Err(error)) => return Err(error),
                None => return Err(Error::TimedOut { last_order: None }),
            }
            if ticker.pause().await.is_none() {
                return Err(Error::TimedOut { last_order: None });
            }
        }
    }

    /// Waits until an outcome is decided. Leave out `outcome_id` for an event
    /// with a single outcome. Checks every 20 seconds unless you say otherwise.
    pub async fn wait_for_settlement(
        &self,
        event_symbol: &str,
        outcome_id: Option<&str>,
        wait: Wait,
    ) -> Result<EventOutcome> {
        let ticker = wait.start(USUAL_SETTLEMENT_CHECK);
        loop {
            match ticker.check(self.get_event_details(event_symbol)).await {
                Some(details) => {
                    let outcome = pick_outcome(details?, outcome_id)?;
                    if outcome.is_settled() {
                        return Ok(outcome);
                    }
                }
                None => return Err(Error::TimedOut { last_order: None }),
            }
            if ticker.pause().await.is_none() {
                return Err(Error::TimedOut { last_order: None });
            }
        }
    }
}

fn pick_outcome(details: EventDetails, outcome_id: Option<&str>) -> Result<EventOutcome> {
    let symbol = details.event_symbol;
    let count = details.outcomes.len();
    let mut outcomes = details.outcomes.into_iter();
    match outcome_id {
        None if count == 1 => outcomes
            .next()
            .ok_or_else(|| Error::Decode("the event had no outcomes".to_owned())),
        None => invalid(format!("{symbol} has {count} outcomes; pass outcome_id")),
        Some(id) => outcomes
            .find(|outcome| outcome.outcome_id == id)
            .ok_or_else(|| Error::InvalidInput(format!("{symbol} has no outcome {id}"))),
    }
}

fn filter_json(filter: &EventFilter) -> Result<Value> {
    let sort = filter.sort.as_ref().unwrap_or(&EventSort::Volume);
    let mut body = json!({ "sortingMode": sort });
    let mut set = |name: &'static str, value: Option<Value>| {
        if let Some(value) = value {
            body[name] = value;
        }
    };
    set("category", filter.category.as_ref().map(|v| json!(v)));
    set("subcategory", filter.subcategory.as_ref().map(|v| json!(v)));
    set("nextToken", filter.next_token.as_ref().map(|v| json!(v)));
    set(
        "displayResolvedEvents",
        filter.display_resolved_events.map(|v| json!(v)),
    );
    set(
        "createdWithinDays",
        filter.created_within_days.map(|v| json!(v)),
    );
    let has_times = filter.resolution_time_start.is_some() || filter.resolution_time_end.is_some();
    if !filter.frequencies.is_empty() {
        let mut filters = json!({
            "eventSymbols": filter.event_symbols,
            "frequencies": filter.frequencies,
        });
        if let Some(time) = filter.resolution_time_start {
            filters["resolutionTimeStart"] = json!(time_text(time));
        }
        if let Some(time) = filter.resolution_time_end {
            filters["resolutionTimeEnd"] = json!(time_text(time));
        }
        set("filters", Some(filters));
    } else if has_times || !filter.event_symbols.is_empty() {
        return invalid("filtering by symbol or time also needs frequencies, such as All");
    }
    Ok(body)
}
