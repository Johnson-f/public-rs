use std::time::Duration;

use crate::common::{QUOTES, answer, answer_first, builder, count, ok, signed_in_server};
use public_rs::{
    Instrument, PublicClient,
    quote::{PriceEvent, PriceField, PriceWatch},
};
use rust_decimal::dec;
use serde_json::json;
use wiremock::{MockServer, ResponseTemplate};

const FASTEST: Duration = Duration::from_millis(100);

fn prices(last: &str, bid: &str) -> ResponseTemplate {
    ok(json!({ "quotes": [{
        "instrument": { "symbol": "AAPL", "type": "EQUITY" },
        "outcome": "SUCCESS", "last": last, "bid": bid, "ask": "11", "volume": last,
    }] }))
}

fn client(server: &MockServer) -> PublicClient {
    builder(server).max_retries(0).build().unwrap()
}

fn watch(server: &MockServer) -> PriceWatch {
    client(server)
        .watch_prices(&[Instrument::equity("AAPL")], FASTEST)
        .unwrap()
}

#[tokio::test]
async fn only_changes_are_reported() {
    let server = signed_in_server().await;
    answer_first(&server, 2, "POST", QUOTES, prices("10", "9")).await;
    answer_first(&server, 1, "POST", QUOTES, prices("10.5", "9")).await;
    answer(&server, "POST", QUOTES, prices("10.5", "9.5")).await;
    let mut watch = watch(&server);
    let mut next = async || match watch.next().await {
        Some(PriceEvent::Changed(change)) => change,
        other => panic!("{other:?}"),
    };
    let change = next().await;
    assert_eq!(
        (change.old.last, change.new.last),
        (Some(dec!(10)), Some(dec!(10.5)))
    );
    assert_eq!(change.changed, [PriceField::Last]);
    assert_eq!(next().await.changed, [PriceField::Bid]);
    assert_eq!(count(&server, QUOTES).await, 4);
}

#[tokio::test]
async fn struggling_is_reported_once_and_then_recovery() {
    let server = signed_in_server().await;
    answer_first(&server, 4, "POST", QUOTES, ResponseTemplate::new(503)).await;
    answer(&server, "POST", QUOTES, prices("10", "9")).await;
    let mut watch = watch(&server).failures_before_notice(3);
    let event = watch.next().await;
    assert!(
        matches!(event, Some(PriceEvent::Struggling(_))),
        "{event:?}"
    );
    assert_eq!(count(&server, QUOTES).await, 3);
    let event = watch.next().await;
    assert!(matches!(event, Some(PriceEvent::Recovered)), "{event:?}");
    assert_eq!(count(&server, QUOTES).await, 5);
}

#[tokio::test]
async fn a_refusal_is_reported_at_once() {
    let server = signed_in_server().await;
    answer(&server, "POST", QUOTES, ResponseTemplate::new(400)).await;
    let event = watch(&server).next().await;
    assert!(
        matches!(event, Some(PriceEvent::Struggling(_))),
        "{event:?}"
    );
    assert_eq!(count(&server, QUOTES).await, 1);
}

#[tokio::test]
async fn pausing_stops_requests_and_stopping_ends_the_watch() {
    let server = signed_in_server().await;
    answer(&server, "POST", QUOTES, prices("10", "9")).await;
    let mut watch = watch(&server);
    let control = watch.control();
    control.pause();
    let task = tokio::spawn(async move { watch.next().await.is_none() });
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert_eq!(count(&server, QUOTES).await, 0);
    control.resume();
    tokio::time::sleep(Duration::from_millis(350)).await;
    assert!(count(&server, QUOTES).await >= 2);
    control.stop();
    let ended = tokio::time::timeout(Duration::from_secs(5), task).await;
    assert!(ended.unwrap().unwrap());
}

#[tokio::test]
async fn the_interval_must_be_reasonable() {
    let server = signed_in_server().await;
    let start = |milliseconds| {
        client(&server).watch_prices(
            &[Instrument::equity("AAPL")],
            Duration::from_millis(milliseconds),
        )
    };
    assert!(start(99).is_err() && start(60_001).is_err());
    let control = start(60_000).unwrap().control();
    assert!(control.set_interval(Duration::ZERO).is_err());
    control.set_interval(FASTEST).unwrap();
    assert_eq!(control.interval(), FASTEST);
    assert!(client(&server).watch_prices(&[], FASTEST).is_err());
}
