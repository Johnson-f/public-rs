use std::time::Duration;

use crate::common::{answer, answer_first, builder, client, count, ok, signed_in_server};
use chrono::{TimeDelta, Utc};
use public_rs::{
    Decimal, Error, Instrument, InstrumentType, PublicClient, Wait, chrono, events::*, orders::*,
};
use rust_decimal::dec;
use serde_json::{Value, json};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::TcpListener,
};
use wiremock::{MockServer, ResponseTemplate};

const ORDER: &str = "/userapigateway/trading/ACC1/order";
const MULTILEG: &str = "/userapigateway/trading/ACC1/order/multileg";
const ONE: &str = "/userapigateway/trading/ACC1/order/order-1";

fn fast() -> Wait {
    Wait::up_to(Duration::from_secs(5)).every(Duration::from_millis(2))
}

fn limit(price: Decimal) -> OrderKind {
    OrderKind::Limit { price }
}

fn one_share() -> OrderRequest {
    OrderRequest::buy(
        Instrument::equity("AAPL"),
        OrderSize::Quantity(dec!(1)),
        limit(dec!(200)),
    )
}

fn accepted() -> ResponseTemplate {
    ok(json!({ "orderId": "order-1" }))
}

fn status(code: u16) -> ResponseTemplate {
    ResponseTemplate::new(code).set_body_json(json!({ "message": "no" }))
}

fn order(status: &str, filled: &str) -> ResponseTemplate {
    ok(json!({
        "orderId": "order-1",
        "instrument": { "symbol": "AAPL", "type": "EQUITY" },
        "type": "LIMIT",
        "side": "BUY",
        "status": status,
        "quantity": "2",
        "filledQuantity": filled,
    }))
}

async fn bodies(server: &MockServer, at: &str) -> Vec<Value> {
    let requests = server.received_requests().await.unwrap();
    requests
        .iter()
        .filter(|request| request.url.path() == at)
        .map(|request| serde_json::from_slice(&request.body).unwrap())
        .collect()
}

fn unconfirmed_id<T: std::fmt::Debug>(result: public_rs::Result<T>) -> String {
    match result {
        Err(Error::Unconfirmed { id, .. }) => id,
        other => panic!("expected Unconfirmed, got {other:?}"),
    }
}

#[tokio::test]
async fn a_clear_refusal_means_no_order() {
    for code in [400, 404, 429] {
        let server = signed_in_server().await;
        answer(&server, "POST", ORDER, status(code)).await;
        let client = builder(&server).max_retries(1).build().unwrap();
        let error = client.place_order(&one_share()).await.unwrap_err();
        assert!(
            !matches!(error, Error::Unconfirmed { .. }),
            "{code}: {error:?}"
        );
    }
}

#[tokio::test]
async fn retries_repeat_the_same_order() {
    let server = signed_in_server().await;
    answer_first(&server, 2, "POST", ORDER, status(503)).await;
    answer(&server, "POST", ORDER, accepted()).await;
    let request = one_share();
    let placed = client(&server).place_order(&request).await.unwrap();
    assert_eq!(placed.id(), "order-1");

    let sent = bodies(&server, ORDER).await;
    assert_eq!(sent.len(), 3);
    assert_eq!(sent[0]["orderId"], request.id().to_string());
    assert!(sent.iter().all(|body| *body == sent[0]));
}

#[tokio::test]
async fn server_failures_without_a_success_are_unconfirmed() {
    for code in [500, 501, 503] {
        let server = signed_in_server().await;
        answer(&server, "POST", ORDER, status(code)).await;
        let request = one_share();
        let result = client(&server).place_order(&request).await;
        assert_eq!(unconfirmed_id(result), request.id().to_string());
    }
}

#[tokio::test]
async fn a_refusal_after_an_unclear_try_is_unconfirmed() {
    let server = signed_in_server().await;
    answer_first(&server, 1, "POST", ORDER, status(503)).await;
    answer(&server, "POST", ORDER, status(400)).await;
    let request = one_share();
    let result = client(&server).place_order(&request).await;
    assert_eq!(unconfirmed_id(result), request.id().to_string());
}

#[tokio::test]
async fn a_timeout_is_unconfirmed() {
    let server = signed_in_server().await;
    let slow = accepted().set_delay(Duration::from_secs(5));
    answer(&server, "POST", ORDER, slow).await;
    let client = builder(&server)
        .timeout(Duration::from_millis(200))
        .max_retries(0)
        .build()
        .unwrap();
    unconfirmed_id(client.place_order(&one_share()).await);
}

/// Reads each order and hangs up without answering.
async fn server_that_hangs_up() -> String {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    tokio::spawn(async move {
        while let Ok((mut socket, _)) = listener.accept().await {
            let mut buffer = [0; 4096];
            let length = socket.read(&mut buffer).await.unwrap_or(0);
            if String::from_utf8_lossy(&buffer[..length]).contains("access-tokens") {
                let body = r#"{"accessToken":"t"}"#;
                let answer = format!(
                    "HTTP/1.1 200 OK\r\nconnection: close\r\ncontent-length: {}\r\n\r\n{body}",
                    body.len()
                );
                let _ = socket.write_all(answer.as_bytes()).await;
            }
        }
    });
    format!("http://{address}")
}

#[tokio::test]
async fn a_dropped_connection_is_unconfirmed() {
    let client = PublicClient::builder("secret")
        .account_id("ACC1")
        .base_url(server_that_hangs_up().await)
        .retry_delay(Duration::from_millis(1))
        .build()
        .unwrap();
    unconfirmed_id(client.place_order(&one_share()).await);
}

#[tokio::test]
async fn never_connecting_is_not_unconfirmed() {
    let client = PublicClient::builder("secret")
        .account_id("ACC1")
        .base_url("http://127.0.0.1:1")
        .max_retries(0)
        .build()
        .unwrap();
    let error = client.place_order(&one_share()).await.unwrap_err();
    assert!(matches!(error, Error::Network(_)), "{error:?}");
}

#[tokio::test]
async fn an_unreadable_success_is_unconfirmed() {
    let server = signed_in_server().await;
    answer(&server, "POST", ORDER, ok(json!({}))).await;
    let request = one_share();
    let result = client(&server).place_order(&request).await;
    assert_eq!(unconfirmed_id(result), request.id().to_string());
}

#[tokio::test]
async fn a_rejected_token_resends_the_same_order() {
    let server = signed_in_server().await;
    answer_first(&server, 1, "POST", ORDER, status(401)).await;
    answer(&server, "POST", ORDER, accepted()).await;
    client(&server).place_order(&one_share()).await.unwrap();
    let sent = bodies(&server, ORDER).await;
    assert_eq!(sent.len(), 2);
    assert_eq!(sent[0], sent[1]);
}

#[tokio::test]
async fn an_unclear_try_is_remembered_across_a_new_token() {
    let server = signed_in_server().await;
    answer_first(&server, 1, "POST", ORDER, status(503)).await;
    answer(&server, "POST", ORDER, status(401)).await;
    unconfirmed_id(client(&server).place_order(&one_share()).await);
}

#[tokio::test]
async fn cancelling_accepts_an_empty_answer_and_can_be_unconfirmed() {
    let server = signed_in_server().await;
    answer_first(&server, 1, "DELETE", ONE, ResponseTemplate::new(200)).await;
    answer(&server, "DELETE", ONE, status(502)).await;
    let client = client(&server);
    client.cancel_order("order-1").await.unwrap();
    assert_eq!(
        unconfirmed_id(client.cancel_order("order-1").await),
        "order-1"
    );
}

#[tokio::test]
async fn replacing_returns_the_new_order_and_can_be_unconfirmed() {
    let server = signed_in_server().await;
    answer_first(
        &server,
        1,
        "PUT",
        ORDER,
        ok(json!({ "orderId": "order-2" })),
    )
    .await;
    answer(&server, "PUT", ORDER, status(500)).await;
    let client = client(&server);
    let request = ReplaceRequest::new("order-1", limit(dec!(201)));
    assert_eq!(
        client.replace_order(&request).await.unwrap().id(),
        "order-2"
    );
    let result = client.replace_order(&request).await;
    assert_eq!(unconfirmed_id(result), request.id().to_string());
}

#[tokio::test]
async fn numbers_are_sent_exactly() {
    let server = signed_in_server().await;
    answer(&server, "POST", ORDER, accepted()).await;
    let client = client(&server);
    let coin = |quantity, price| {
        OrderRequest::buy(
            Instrument::crypto("DOGE"),
            OrderSize::Quantity(quantity),
            limit(price),
        )
    };
    client
        .place_order(&coin(dec!(0.000001), dec!(0.1234)))
        .await
        .unwrap();
    client.place_order(&coin(dec!(10), dec!(7))).await.unwrap();
    let sent = bodies(&server, ORDER).await;
    assert_eq!(sent[0]["quantity"], "0.000001");
    assert_eq!(sent[0]["limitPrice"], "0.1234");
    assert_eq!(sent[1]["quantity"], "10.00000");
    assert_eq!(sent[1]["limitPrice"], "7.00");
}

async fn is_refused(server: &MockServer, order: OrderRequest) -> bool {
    match client(server).place_order(&order).await {
        Ok(_) => false,
        Err(Error::InvalidInput(_)) => true,
        Err(error) => panic!("{error:?}"),
    }
}

#[tokio::test]
async fn impossible_orders_are_refused_before_sending() {
    let server = signed_in_server().await;
    let stock = |size, kind| OrderRequest::buy(Instrument::equity("AAPL"), size, kind);
    let one = OrderSize::Quantity(dec!(1));
    let event = |quantity, price| {
        OrderRequest::buy(
            Instrument::new("E", InstrumentType::EventContract),
            OrderSize::Quantity(quantity),
            limit(price),
        )
    };
    let until = |days| one_share().expiry(Expiry::GoodTill(Utc::now() + TimeDelta::days(days)));
    let lot = TaxLotChoice {
        tax_lot_id: "lot".to_owned(),
        quantity: dec!(1),
    };
    for (what, order) in [
        (
            "zero quantity",
            stock(OrderSize::Quantity(dec!(0)), OrderKind::Market),
        ),
        (
            "negative amount",
            stock(OrderSize::Amount(dec!(-5)), OrderKind::Market),
        ),
        (
            "part of a cent",
            stock(OrderSize::Amount(dec!(1.005)), OrderKind::Market),
        ),
        ("free", stock(one, limit(dec!(0)))),
        (
            "negative stop",
            stock(
                one,
                OrderKind::Stop {
                    stop_price: dec!(-1),
                },
            ),
        ),
        ("91 days", until(91)),
        ("yesterday", until(-1)),
        (
            "blank symbol",
            OrderRequest::buy(Instrument::equity(" "), one, OrderKind::Market),
        ),
        ("nine tax lots", one_share().tax_lots(vec![lot; 9])),
        ("event price", event(dec!(1), dec!(0.431))),
        ("event quantity", event(dec!(1.001), dec!(0.43))),
    ] {
        assert!(is_refused(&server, order).await, "{what}");
    }
    assert_eq!(count(&server, ORDER).await, 0);
}

#[tokio::test]
async fn automatic_exits_follow_publics_rules() {
    use ExitsKind::{Bracket, OneCancelsOther, OneTriggersOther};
    let server = signed_in_server().await;
    answer(&server, "POST", ORDER, accepted()).await;
    let exits = |kind| Exits {
        kind,
        take_profit: Some(dec!(250)),
        stop_loss: None,
    };
    let stock = |quantity, kind| {
        OrderRequest::buy(
            Instrument::equity("AAPL"),
            OrderSize::Quantity(quantity),
            kind,
        )
    };
    let two = |kind| stock(dec!(2), kind);
    let entry = limit(dec!(200));
    let stop_loss = |stop_price, limit_price| Exits {
        stop_loss: Some(StopLoss {
            stop_price,
            limit_price,
        }),
        ..exits(Bracket)
    };
    let coin = OrderRequest::buy(
        Instrument::crypto("BTC"),
        OrderSize::Quantity(dec!(2)),
        entry,
    );
    let option = OrderRequest::buy(
        Instrument::option("AAPL261218C00190000"),
        OrderSize::Quantity(dec!(2)),
        entry,
    );
    for (what, order) in [
        ("bracket", two(entry).exits(exits(Bracket))),
        (
            "market entry",
            two(OrderKind::Market).exits(exits(OneTriggersOther)),
        ),
        (
            "one cancels other",
            two(entry).exits(exits(OneCancelsOther)),
        ),
        ("option", option.exits(exits(Bracket))),
        (
            "regular hours",
            two(entry)
                .session(MarketSession::Core)
                .exits(exits(Bracket)),
        ),
        (
            "stop loss",
            two(entry).exits(stop_loss(dec!(190), Some(dec!(189)))),
        ),
    ] {
        assert!(!is_refused(&server, order).await, "{what}");
    }
    let nothing = Exits {
        take_profit: None,
        ..exits(Bracket)
    };
    let free = Exits {
        take_profit: Some(dec!(0)),
        ..exits(Bracket)
    };
    let in_dollars = OrderRequest::buy(
        Instrument::equity("AAPL"),
        OrderSize::Amount(dec!(100)),
        entry,
    );
    for (what, order) in [
        ("no exit", two(entry).exits(nothing)),
        ("free exit", two(entry).exits(free)),
        ("free stop", two(entry).exits(stop_loss(dec!(0), None))),
        (
            "free stop limit",
            two(entry).exits(stop_loss(dec!(190), Some(dec!(0)))),
        ),
        ("coin", coin.exits(exits(Bracket))),
        (
            "part of a share",
            stock(dec!(1.5), entry).exits(exits(Bracket)),
        ),
        ("dollars", in_dollars.exits(exits(Bracket))),
        (
            "long hours",
            two(entry)
                .session(MarketSession::Extended)
                .exits(exits(Bracket)),
        ),
        (
            "one cancels other at market",
            two(OrderKind::Market).exits(exits(OneCancelsOther)),
        ),
        (
            "stop entry",
            two(OrderKind::Stop {
                stop_price: dec!(1),
            })
            .exits(exits(Bracket)),
        ),
    ] {
        assert!(is_refused(&server, order).await, "{what}");
    }
}

#[tokio::test]
async fn multi_leg_orders_are_checked() {
    let server = signed_in_server().await;
    answer(&server, "POST", MULTILEG, accepted()).await;
    let client = client(&server);
    let option = |ratio| {
        Leg::option(
            "AAPL261218C00190000",
            OrderSide::Buy,
            OpenCloseIndicator::Open,
            ratio,
        )
    };
    let stock = || Leg::equity("AAPL", OrderSide::Buy, 100);
    let order = |legs, quantity| MultiLegOrder::new(legs, quantity, dec!(1));
    for good in [
        vec![option(1); 2],
        vec![option(1); 6],
        vec![stock(), option(1)],
    ] {
        client.place_multileg_order(&order(good, 1)).await.unwrap();
    }
    for bad in [
        order(vec![option(1)], 1),
        order(vec![option(1); 7], 1),
        order(vec![stock(), stock()], 1),
        order(vec![option(1); 2], 0),
        order(vec![option(1), option(0)], 1),
        order(vec![option(1); 2], 1).estimate_session(MarketSession::Core),
    ] {
        let error = client.place_multileg_order(&bad).await.unwrap_err();
        assert!(matches!(error, Error::InvalidInput(_)), "{bad:?}");
    }
}

#[test]
fn spreads_with_the_wrong_strikes_are_refused() {
    use SpreadKind::{CallCredit, CallDebit, PutCredit, PutDebit};
    const C190: &str = "AAPL261218C00190000";
    const C195: &str = "AAPL261218C00195000";
    const P190: &str = "AAPL261218P00190000";
    const P195: &str = "AAPL261218P00195000";
    let make = |kind, sell, buy, price| MultiLegOrder::spread(kind, sell, buy, 1, price);
    for (kind, sell, buy) in [
        (CallCredit, C190, C195),
        (CallDebit, C195, C190),
        (PutCredit, P195, P190),
        (PutDebit, P190, P195),
    ] {
        assert!(make(kind, sell, buy, dec!(1)).is_ok(), "{kind:?}");
        assert!(make(kind, buy, sell, dec!(1)).is_err(), "{kind:?} reversed");
        assert!(make(kind, sell, sell, dec!(1)).is_err(), "{kind:?} same");
        assert!(
            make(kind, sell, buy, dec!(-1)).is_err(),
            "{kind:?} negative"
        );
    }
    assert!(make(CallCredit, C190, P195, dec!(1)).is_err());
    assert!(make(CallCredit, P190, P195, dec!(1)).is_err());
    assert!(make(CallCredit, C190, "MSFT261218C00195000", dec!(1)).is_err());
    assert!(make(CallCredit, C190, "AAPL261219C00195000", dec!(1)).is_err());
}

#[test]
fn event_contract_prices_are_whole_cents_between_0_and_1() {
    let buy = |price| OrderRequest::buy_event_contract_at("E", dec!(1), price).is_ok();
    assert!(buy(dec!(0.01)) && buy(dec!(0.99)));
    for bad in [dec!(0), dec!(1), dec!(0.005), dec!(0.431), dec!(-0.5)] {
        assert!(!buy(bad), "{bad}");
    }
    let no_price: EventContract = serde_json::from_value(json!({ "symbol": "E" })).unwrap();
    assert!(OrderRequest::buy_event_contract(&no_price, dec!(1)).is_err());
}

#[tokio::test]
async fn waiting_starts_even_if_the_order_is_not_listed_yet() {
    let server = signed_in_server().await;
    answer_first(&server, 2, "GET", ONE, status(404)).await;
    answer_first(&server, 1, "GET", ONE, order("NEW", "0")).await;
    answer(&server, "GET", ONE, order("FILLED", "2")).await;
    let placed = client(&server).track_order("order-1");
    let filled = placed.wait_for_fill(fast()).await.unwrap();
    assert_eq!(filled.status, OrderStatus::Filled);
    assert_eq!(count(&server, ONE).await, 4);
}

#[tokio::test]
async fn waiting_for_a_fill_stops_when_the_order_ends() {
    for ending in ["REJECTED", "CANCELLED", "EXPIRED", "REPLACED"] {
        let server = signed_in_server().await;
        answer(&server, "GET", ONE, order(ending, "0")).await;
        let placed = client(&server).track_order("order-1");
        match placed.wait_for_fill(fast()).await {
            Err(Error::OrderEnded { order }) => assert_eq!(order.status.as_str(), ending),
            other => panic!("{ending}: {other:?}"),
        }
        assert_eq!(count(&server, ONE).await, 1);
        placed.wait_until_final(fast()).await.unwrap();
    }
}

#[tokio::test]
async fn a_timeout_returns_the_order_as_last_seen() {
    let server = signed_in_server().await;
    answer(&server, "GET", ONE, order("PARTIALLY_FILLED", "1")).await;
    let wait = Wait::up_to(Duration::from_millis(300)).every(Duration::from_millis(20));
    let placed = client(&server).track_order("order-1");
    match placed.wait_for_fill(wait).await {
        Err(Error::TimedOut {
            last_order: Some(order),
        }) => assert_eq!(order.filled_quantity, Some(dec!(1))),
        other => panic!("{other:?}"),
    }
}

#[tokio::test]
async fn watching_reports_changes_until_the_order_ends() {
    let server = signed_in_server().await;
    for (times, status, filled) in [
        (2, "NEW", "0"),
        (2, "PARTIALLY_FILLED", "1"),
        (1, "PARTIALLY_FILLED", "1.5"),
    ] {
        answer_first(&server, times, "GET", ONE, order(status, filled)).await;
    }
    answer(&server, "GET", ONE, order("FILLED", "2")).await;
    let mut watch = client(&server)
        .track_order("order-1")
        .watch(Duration::from_millis(1));
    let mut seen = Vec::new();
    while let Some(update) = watch.next().await {
        let update = update.unwrap();
        seen.push((
            update.old_status.map(|status| status.to_string()),
            update.order.status.to_string(),
            update.order.filled_quantity.unwrap().to_string(),
        ));
    }
    let change = |old: Option<&str>, new: &str, filled: &str| {
        (old.map(str::to_owned), new.to_owned(), filled.to_owned())
    };
    assert_eq!(
        seen,
        [
            change(None, "NEW", "0"),
            change(Some("NEW"), "PARTIALLY_FILLED", "1"),
            change(Some("PARTIALLY_FILLED"), "PARTIALLY_FILLED", "1.5"),
            change(Some("PARTIALLY_FILLED"), "FILLED", "2"),
        ]
    );
}
