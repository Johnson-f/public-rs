use std::time::Duration;

use crate::common::{answer, answer_first, client, count, ok, signed_in_server};
use chrono::{TimeDelta, Utc};
use public_rs::{
    Error, Instrument, InstrumentType, PublicClient, Wait,
    account::*,
    chart::*,
    chrono,
    events::{EventSeries, *},
};
use serde_json::{Value, json};

const SUMMARY: &str = "/userapigateway/eventcontract/summary";
const DETAILS: &str = "/userapigateway/eventcontract/details/E";
const GREEKS: &str = "/userapigateway/option-details/ACC1/greeks";

fn is_invalid<T>(result: public_rs::Result<T>) -> bool {
    matches!(result, Err(Error::InvalidInput(_)))
}

fn fast() -> Wait {
    Wait::up_to(Duration::from_secs(5)).every(Duration::from_millis(2))
}

/// An event of `series` that closes `minutes` from now.
fn event(series: &str, id: &str, minutes: i64) -> Value {
    json!({
        "eventSymbol": format!("KALSHI.{series}-{id}"),
        "title": id,
        "resolutionTime": Utc::now() + TimeDelta::minutes(minutes),
    })
}

fn series() -> EventSeries {
    EventSeries::new("kxbtc15m", EventFrequency::FifteenMinutes)
}

#[tokio::test]
async fn too_few_or_too_many_symbols_are_refused() {
    let server = signed_in_server().await;
    answer(&server, "GET", GREEKS, ok(json!({ "greeks": [] }))).await;
    let client = client(&server);
    for (number, allowed) in [(0, false), (1, true), (250, true), (251, false)] {
        let symbols = vec!["AAPL261218C00190000"; number];
        let result = client.get_option_greeks(&symbols).await;
        assert_eq!(result.is_ok(), allowed, "{number}");
    }
    let day = EventChartPeriod::Day;
    assert!(is_invalid(
        client.get_event_contract_bars("E", &day, &[" "]).await
    ));
    assert!(is_invalid(
        client.get_event_contract_bars("E", &day, &["A"; 9]).await
    ));
}

#[tokio::test]
async fn impossible_lookups_are_refused() {
    let server = signed_in_server().await;
    let client = client(&server);
    let since_purchase = BarsRequest::new(Instrument::equity("AAPL"), BarPeriod::SincePurchase);
    assert!(is_invalid(client.get_bars(&since_purchase).await));
    let bond = Instrument::new("X", InstrumentType::Bond);
    assert!(is_invalid(
        client
            .get_bars(&BarsRequest::new(bond, BarPeriod::Day))
            .await
    ));
    for bad in ["", " ", ".", ".."] {
        assert!(is_invalid(client.get_order(bad).await), "{bad:?}");
        assert!(is_invalid(client.cancel_order(bad).await), "{bad:?}");
    }
    let without_frequency = EventFilter {
        event_symbols: vec!["E".to_owned()],
        ..EventFilter::default()
    };
    assert!(is_invalid(
        client.get_event_summary(&without_frequency).await
    ));
}

#[tokio::test]
async fn unknown_words_are_kept() {
    let server = signed_in_server().await;
    let page = json!({ "transactions": [{
        "timestamp": "2026-12-18T15:30:00Z", "id": "1", "type": "GIFT",
        "subType": "SURPRISE", "accountNumber": "ACC1", "symbol": "AAPL",
    }] });
    answer(
        &server,
        "GET",
        "/userapigateway/trading/ACC1/history",
        ok(page),
    )
    .await;
    let page = client(&server)
        .get_history(&HistoryFilter::default())
        .await
        .unwrap();
    let kind = &page.transactions[0].transaction_type;
    assert_eq!(format!("{kind:?}"), r#"Other("GIFT")"#);
}

#[tokio::test]
async fn the_current_event_closes_soonest_across_all_pages() {
    let server = signed_in_server().await;
    let resolved = {
        let mut event = event("KXBTC15M", "resolved", 1);
        event["resolved"] = json!(true);
        event
    };
    let first = json!({ "nextToken": "p2", "content": [
        event("KXBTC15M", "over", -1), event("KXBTC15M", "late", 30), event("OTHER", "x", 2),
    ] });
    let second = json!({ "nextToken": "p2", "content": [
        event("KXBTC15M", "soon", 15), resolved,
    ] });
    answer_first(&server, 1, "POST", SUMMARY, ok(first)).await;
    answer(&server, "POST", SUMMARY, ok(second)).await;
    let found = client(&server).get_current_event(&series()).await.unwrap();
    assert_eq!(found.unwrap().event_symbol, "KALSHI.KXBTC15M-soon");
    assert_eq!(
        count(&server, SUMMARY).await,
        2,
        "a repeated page token ends it"
    );
}

#[tokio::test]
async fn waits_for_the_next_event_or_gives_up() {
    let server = signed_in_server().await;
    answer_first(&server, 2, "POST", SUMMARY, ok(json!({ "content": [] }))).await;
    let page = json!({ "content": [event("KXBTC15M", "new", 15)] });
    answer_first(&server, 1, "POST", SUMMARY, ok(page)).await;
    answer(&server, "POST", SUMMARY, ok(json!({ "content": [] }))).await;
    let client = client(&server);
    let found = client
        .wait_for_current_event(&series(), fast())
        .await
        .unwrap();
    assert_eq!(found.event_symbol, "KALSHI.KXBTC15M-new");
    let short = Wait::up_to(Duration::from_millis(50)).every(Duration::from_millis(5));
    let result = client.wait_for_current_event(&series(), short).await;
    assert!(matches!(result, Err(Error::TimedOut { .. })), "{result:?}");
}

fn details(outcomes: &[(&str, &str)]) -> Value {
    let outcomes: Vec<_> = outcomes
        .iter()
        .map(|(id, state)| {
            json!({
                "outcomeId": id, "outcomeState": state, "settledOutcome": "SETTLED_OUTCOME_YES",
                "state": state, "name": id, "title": id,
                "contracts": [
                    { "symbol": format!("{id}-Y"), "predictedOutcome": "YES" },
                    { "symbol": format!("{id}-N"), "predictedOutcome": "NO" },
                ],
            })
        })
        .collect();
    json!({ "eventSymbol": "E", "title": "E", "outcomes": outcomes })
}

async fn settle(client: &PublicClient, id: Option<&str>) -> public_rs::Result<EventOutcome> {
    client.wait_for_settlement("E", id, fast()).await
}

#[tokio::test]
async fn settlement_waits_and_needs_a_clear_outcome() {
    let server = signed_in_server().await;
    let open = details(&[("a", "STATE_OPEN"), ("b", "STATE_OPEN")]);
    let done = details(&[("a", "STATE_OPEN"), ("b", "STATE_SETTLED")]);
    answer_first(&server, 2, "GET", DETAILS, ok(open)).await;
    answer(&server, "GET", DETAILS, ok(done)).await;
    let client = client(&server);
    let outcome = settle(&client, Some("b")).await.unwrap();
    assert_eq!(outcome.outcome_id, "b");
    assert_eq!(count(&server, DETAILS).await, 3);
    assert!(is_invalid(settle(&client, None).await));
    assert!(is_invalid(settle(&client, Some("zzz")).await));
}
