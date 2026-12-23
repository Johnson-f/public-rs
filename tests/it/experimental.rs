use std::time::Duration;

use crate::common::{PORTFOLIO, answer, answer_first, client, count, ok, signed_in_server};
use public_rs::{
    Error, FlattenStep, Instrument, Result, Wait,
    experimental::{FlattenAndShort, FlattenedAndShorted, flatten_and_go_short},
    orders::{OrderKind, OrderRequest, OrderSize},
};
use rust_decimal::dec;
use serde_json::{Value, json};
use wiremock::{MockServer, ResponseTemplate};

const ORDER: &str = "/userapigateway/trading/ACC1/order";
const SELL: &str = "/userapigateway/trading/ACC1/order/sell-1";

fn holding(quantity: &str) -> ResponseTemplate {
    let mut portfolio: Value =
        serde_json::from_str(include_str!("../fixtures/portfolio.json")).unwrap();
    let position = |symbol: &str, kind: &str, quantity: &str| {
        json!({
            "instrument": { "symbol": symbol, "name": symbol, "type": kind },
            "quantity": quantity,
        })
    };
    portfolio["positions"] = json!([
        position("AAPL", "EQUITY", quantity),
        position("MSFT", "EQUITY", "7"),
        position("AAPL", "OPTION", "9"),
    ]);
    ok(portfolio)
}

fn sell_order(status: &str) -> ResponseTemplate {
    ok(json!({
        "orderId": "sell-1", "instrument": { "symbol": "AAPL", "type": "EQUITY" },
        "type": "MARKET", "side": "SELL", "status": status,
    }))
}

fn placed(id: &str) -> ResponseTemplate {
    ok(json!({ "orderId": id }))
}

async fn run(server: &MockServer) -> (FlattenAndShort, Result<FlattenedAndShorted>) {
    let wait = Wait::up_to(Duration::from_millis(500)).every(Duration::from_millis(5));
    let short = OrderRequest::short("aapl", dec!(5), OrderKind::Market);
    let request = FlattenAndShort::new(short).wait(wait);
    let result = flatten_and_go_short(&client(server), &request).await;
    (request, result)
}

/// Checks that it stopped at `step` after sending `orders` orders, and returns
/// the sell order it names.
async fn stopped(server: &MockServer, step: FlattenStep, orders: usize) -> (Option<String>, Error) {
    let (request, result) = run(server).await;
    let Err(Error::FlattenStopped {
        step: actual,
        sell_order_id,
        source,
    }) = result
    else {
        panic!("{result:?}");
    };
    assert_eq!(actual, step, "{source:?}");
    assert_eq!(count(server, ORDER).await, orders);
    if matches!(*source, Error::Unconfirmed { .. }) {
        assert_eq!(sell_order_id, Some(request.sell_order_id().to_string()));
    }
    (sell_order_id, *source)
}

#[tokio::test]
async fn with_nothing_to_sell_only_the_short_is_sent() {
    for quantity in ["0", "-3"] {
        let server = signed_in_server().await;
        answer(&server, "GET", PORTFOLIO, holding(quantity)).await;
        answer(&server, "POST", ORDER, placed("short-1")).await;
        let done = run(&server).await.1.unwrap();
        assert!(done.sell.is_none());
        assert_eq!(done.short.id(), "short-1");
        assert_eq!(count(&server, ORDER).await, 1);
    }
}

#[tokio::test]
async fn sells_everything_first_then_shorts() {
    let server = signed_in_server().await;
    answer_first(&server, 1, "GET", PORTFOLIO, holding("2.5")).await;
    answer(&server, "GET", PORTFOLIO, holding("0")).await;
    answer_first(&server, 1, "POST", ORDER, placed("sell-1")).await;
    answer(&server, "POST", ORDER, placed("short-1")).await;
    answer_first(&server, 2, "GET", SELL, sell_order("NEW")).await;
    answer(&server, "GET", SELL, sell_order("FILLED")).await;
    let (request, result) = run(&server).await;
    let done = result.unwrap();
    assert_eq!(done.initial_quantity, dec!(2.5));
    assert_eq!(done.sell.unwrap().order_id, "sell-1");

    let requests = server.received_requests().await.unwrap();
    let steps: Vec<_> = requests.iter().map(|r| r.url.path()).collect();
    assert_eq!(
        steps[1..],
        [PORTFOLIO, ORDER, SELL, SELL, SELL, PORTFOLIO, ORDER]
    );
    let sell: Value = serde_json::from_slice(&requests[2].body).unwrap();
    let short: Value = serde_json::from_slice(&requests[7].body).unwrap();
    assert_eq!(
        sell,
        json!({
            "orderId": request.sell_order_id(), "orderSide": "SELL", "orderType": "MARKET",
            "instrument": { "symbol": "AAPL", "type": "EQUITY" }, "quantity": "2.50000",
            "openCloseIndicator": "CLOSE", "expiration": { "timeInForce": "DAY" },
        })
    );
    assert_eq!(
        (&short["quantity"], &short["openCloseIndicator"]),
        (&json!("5.00000"), &json!("OPEN"))
    );
}

#[tokio::test]
async fn no_short_is_sent_if_the_sale_does_not_finish() {
    for status in ["NEW", "REJECTED"] {
        let server = signed_in_server().await;
        answer(&server, "GET", PORTFOLIO, holding("2")).await;
        answer(&server, "POST", ORDER, placed("sell-1")).await;
        answer(&server, "GET", SELL, sell_order(status)).await;
        let (id, source) = stopped(&server, FlattenStep::WaitingForSell, 1).await;
        assert_eq!(id.as_deref(), Some("sell-1"));
        let expected = if status == "NEW" {
            matches!(source, Error::TimedOut { .. })
        } else {
            matches!(source, Error::OrderEnded { .. })
        };
        assert!(expected, "{source:?}");
    }
}

#[tokio::test]
async fn no_short_is_sent_if_the_sell_order_is_refused_or_unclear() {
    let server = signed_in_server().await;
    answer(&server, "GET", PORTFOLIO, holding("2")).await;
    answer(&server, "POST", ORDER, ResponseTemplate::new(400)).await;
    let (id, _) = stopped(&server, FlattenStep::PlacingSell, 1).await;
    assert_eq!(id, None);

    let server = signed_in_server().await;
    answer(&server, "GET", PORTFOLIO, holding("2")).await;
    answer(&server, "POST", ORDER, ResponseTemplate::new(503)).await;
    let (id, _) = stopped(&server, FlattenStep::PlacingSell, 4).await;
    assert!(id.is_some());
}

#[tokio::test]
async fn no_short_is_sent_if_shares_remain() {
    let server = signed_in_server().await;
    answer_first(&server, 1, "GET", PORTFOLIO, holding("2")).await;
    answer(&server, "GET", PORTFOLIO, holding("0.5")).await;
    answer(&server, "POST", ORDER, placed("sell-1")).await;
    answer(&server, "GET", SELL, sell_order("FILLED")).await;
    let (id, source) = stopped(&server, FlattenStep::CheckingHolding, 1).await;
    assert_eq!(id.as_deref(), Some("sell-1"));
    assert!(matches!(source, Error::StillHolding { quantity } if quantity == dec!(0.5)));
}

#[tokio::test]
async fn a_bad_short_order_stops_before_anything_is_sold() {
    let server = signed_in_server().await;
    let client = client(&server);
    let not_a_short = OrderRequest::buy(
        Instrument::equity("AAPL"),
        OrderSize::Quantity(dec!(1)),
        OrderKind::Market,
    );
    let empty = OrderRequest::short("AAPL", dec!(0), OrderKind::Market);
    for bad in [not_a_short, empty] {
        let result = flatten_and_go_short(&client, &FlattenAndShort::new(bad)).await;
        assert!(matches!(result, Err(Error::InvalidInput(_))), "{result:?}");
    }
    assert!(server.received_requests().await.unwrap().is_empty());
}
