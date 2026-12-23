mod common;

use common::*;
use public_rs::models::*;
use public_rs::{Decimal, Error};
use serde_json::{Value, json};
use wiremock::MockServer;
use wiremock::matchers::{body_json, method, path};

fn dec(text: &str) -> Option<Decimal> {
    Some(text.parse().unwrap())
}

#[tokio::test]
async fn quotes_load() {
    let server = signed_in_server().await;
    let body: Value = serde_json::from_str(include_str!("fixtures/quotes.json")).unwrap();
    wiremock::Mock::given(method("POST"))
        .and(path(QUOTES))
        .and(body_json(json!({ "instruments": [
            { "symbol": "AAPL", "type": "EQUITY" },
            { "symbol": "AAPL270115C00180000", "type": "OPTION" },
            { "symbol": "BTC", "type": "CRYPTO" },
            { "symbol": "SPX", "type": "INDEX" }
        ]})))
        .respond_with(ok(body))
        .mount(&server)
        .await;
    let quotes = client(&server)
        .get_quotes(&[
            Instrument::equity("AAPL"),
            Instrument::option("AAPL270115C00180000"),
            Instrument::crypto("BTC"),
            Instrument::index("SPX"),
        ])
        .await
        .unwrap();
    let [stock, option, coin, bond, unfamiliar] = &quotes[..] else {
        panic!("{quotes:?}")
    };

    assert_eq!(stock.instrument, Instrument::equity("AAPL"));
    assert_eq!(stock.outcome, QuoteOutcome::Success);
    assert_eq!(stock.last, dec("271.32"));
    assert!(stock.last_timestamp.is_some());
    assert_eq!(stock.bid, dec("271.30"));
    assert_eq!(stock.bid_size, dec("100"));
    assert!(stock.bid_timestamp.is_some());
    assert_eq!(stock.ask, dec("271.34"));
    assert_eq!(stock.ask_size, dec("10"));
    assert!(stock.ask_timestamp.is_some());
    assert_eq!(stock.volume, dec("6321507.562155"));
    assert_eq!(stock.previous_close, dec("270"));
    let change = stock.one_day_change.as_ref().unwrap();
    assert_eq!(change.change, dec("1.32"));
    assert_eq!(change.percent_change, dec("0.49"));

    assert_eq!(option.open_interest, dec("4200"));
    let details = option.option_details.as_ref().unwrap();
    assert_eq!(details.strike_price, dec("180").unwrap());
    assert_eq!(details.mid_price, dec("91.50"));
    let greeks = details.greeks.as_ref().unwrap();
    assert_eq!(greeks.delta, dec("0.95"));
    assert_eq!(greeks.gamma, dec("0.01"));
    assert_eq!(greeks.theta, dec("-0.05"));
    assert_eq!(greeks.vega, dec("0.10"));
    assert_eq!(greeks.rho, dec("0.20"));
    assert_eq!(greeks.implied_volatility, dec("0.31"));

    assert_eq!(coin.last, dec("0.00001234"));
    assert_eq!(coin.bid_size, dec("0.5"));

    let details = bond.bond_details.as_ref().unwrap();
    assert_eq!(details.ask_min_size, dec("1000"));
    assert_eq!(details.bid_min_size, dec("2000"));
    assert_eq!(details.ask_markup, dec("0.5"));
    assert_eq!(details.bid_markup, dec("0.4"));
    assert_eq!(details.suggested_buy_price, dec("99.50"));
    assert_eq!(details.suggested_sell_price, dec("99.10"));
    assert_eq!(details.min_buy_amount, dec("1000"));
    assert_eq!(details.min_buy_increment_amount, dec("100"));

    assert_eq!(unfamiliar.outcome, QuoteOutcome::Other("DELAYED".into()));
    assert_eq!((unfamiliar.last, unfamiliar.bid), (None, None));
}

#[tokio::test]
async fn an_empty_list_is_refused_before_sending() {
    let server = MockServer::start().await;
    let error = client(&server).get_quotes(&[]).await.unwrap_err();
    assert!(matches!(error, Error::InvalidInput(_)), "{error:?}");
    assert!(server.received_requests().await.unwrap().is_empty());
}
