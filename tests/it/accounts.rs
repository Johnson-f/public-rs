use crate::{common, common::*};
use chrono::{TimeZone, Utc};
use public_rs::{Decimal, Error, InstrumentType, account::*, orders::*};
use serde_json::{Value, json};
use wiremock::MockServer;

fn dec(text: &str) -> Decimal {
    text.parse().unwrap()
}

fn portfolio_json() -> Value {
    serde_json::from_str(include_str!("../fixtures/portfolio.json")).unwrap()
}

async fn load(body: Value) -> public_rs::Result<Portfolio> {
    let server = signed_in_server().await;
    answer(&server, "GET", PORTFOLIO, ok(body)).await;
    client(&server).get_portfolio().await
}

#[tokio::test]
async fn accounts_load_even_with_new_words() {
    let server = signed_in_server().await;
    let body = json!({ "accounts": [
        {
            "accountId": "ACC1",
            "accountType": "BROKERAGE",
            "optionsLevel": "LEVEL_2",
            "brokerageAccountType": "MARGIN",
            "tradePermissions": "BUY_AND_SELL"
        },
        { "accountId": "ACC2", "accountType": "CUSTODIAL", "optionsLevel": "LEVEL_9" }
    ]});
    answer(&server, "GET", ACCOUNTS, ok(body)).await;
    let accounts = client(&server).get_accounts().await.unwrap();

    assert_eq!(accounts[0].account_id, "ACC1");
    assert_eq!(accounts[0].account_type, AccountType::Brokerage);
    assert_eq!(accounts[0].options_level, Some(OptionsLevel::Level2));
    assert_eq!(
        accounts[0].brokerage_account_type,
        Some(BrokerageAccountType::Margin)
    );
    assert_eq!(
        accounts[0].trade_permissions,
        Some(TradePermissions::BuyAndSell)
    );
    assert_eq!(
        accounts[1].account_type,
        AccountType::Other("CUSTODIAL".into())
    );
    assert_eq!(accounts[1].account_type.to_string(), "CUSTODIAL");
    assert_eq!(accounts[1].trade_permissions, None);
}

#[tokio::test]
async fn a_full_portfolio_loads() {
    let portfolio = load(portfolio_json()).await.unwrap();

    assert_eq!(portfolio.account_id, "ACC1");
    assert_eq!(
        portfolio.buying_power.cash_only_buying_power,
        dec("1000.50")
    );
    assert_eq!(portfolio.buying_power.buying_power, dec("2001"));
    assert_eq!(portfolio.buying_power.options_buying_power, dec("1000.50"));
    assert_eq!(
        portfolio.buying_power.day_trade_buying_power,
        Some(dec("4002"))
    );
    assert_eq!(portfolio.equity[0].asset_type, AssetType::Stock);
    assert_eq!(
        portfolio.equity[0].percentage_of_portfolio,
        Some(dec("23.08"))
    );
    assert_eq!(
        portfolio.equity[1].asset_type,
        AssetType::Other("MOON_ROCKS".into())
    );
    assert_eq!(portfolio.cash, Some(dec("1000.50")));
    assert_eq!(portfolio.total_account_value, Some(dec("1300.71")));
    let withdraw = portfolio.available_to_withdraw.unwrap();
    assert_eq!(withdraw.cash_only_available_to_withdraw, dec("900"));
    assert_eq!(withdraw.available_to_withdraw, dec("950"));

    let position = &portfolio.positions[0];
    assert_eq!(position.instrument.name, "World Stock Fund");
    assert_eq!(position.instrument.instrument_type, InstrumentType::Equity);
    assert_eq!(position.quantity, dec("2"));
    assert!(position.opened_at.is_some());
    assert_eq!(position.current_value, Some(dec("300.21")));
    assert_eq!(position.percent_of_portfolio, Some(dec("23.08")));
    let last = position.last_price.as_ref().unwrap();
    assert_eq!(last.last_price, Some(dec("150.105")));
    assert!(last.timestamp.is_some());
    let gain = position.instrument_gain.as_ref().unwrap();
    assert_eq!(gain.gain_value, Some(dec("1.10")));
    assert_eq!(gain.gain_percentage, Some(dec("0.74")));
    let daily = position.position_daily_gain.as_ref().unwrap();
    assert_eq!(daily.gain_value, Some(dec("-2.20")));
    let cost = position.cost_basis.as_ref().unwrap();
    assert_eq!(cost.total_cost, Some(dec("290")));
    assert_eq!(cost.unit_cost, Some(dec("145")));
    assert_eq!(cost.gain_value, Some(dec("10.21")));
    assert_eq!(cost.gain_percentage, Some(dec("3.52")));
    assert!(cost.last_update.is_some());
    assert_eq!(position.strategy_ids, ["S1"]);

    let strategy = &portfolio.strategies.as_ref().unwrap()[0];
    assert_eq!(strategy.strategy_id, "S1");
    assert_eq!(strategy.display_name, "$180/$185 Call Spread");
    assert_eq!(strategy.current_value, Some(dec("500")));
    assert_eq!(strategy.percent_of_portfolio, Some(dec("2.5")));
    assert!(strategy.last_price.is_some());
    assert!(strategy.position_daily_gain.is_some());
    assert!(strategy.cost_basis.is_some());
    assert_eq!(strategy.option_legs[1].position_type, PositionType::Short);
    assert_eq!(strategy.option_legs[1].ratio_quantity, dec("1"));
}

#[tokio::test]
async fn open_orders_load() {
    let portfolio = load(portfolio_json()).await.unwrap();

    let order = &portfolio.orders[0];
    assert_eq!(order.order_id, "O1");
    assert_eq!(order.bracket_id.as_deref(), Some("B1"));
    assert_eq!(
        order.created_at,
        Some(Utc.with_ymd_and_hms(2026, 12, 22, 20, 0, 0).unwrap())
    );
    assert_eq!(order.order_type, OrderType::TrailingStopLimit);
    assert_eq!(order.side, OrderSide::Sell);
    assert_eq!(order.status, OrderStatus::PartiallyFilled);
    assert_eq!(order.quantity, Some(dec("2")));
    assert_eq!(order.notional_value, None);
    let expiration = order.expiration.as_ref().unwrap();
    assert_eq!(expiration.time_in_force, Some(TimeInForce::GoodTillDate));
    assert!(expiration.expiration_time.is_some());
    assert_eq!(order.limit_price, Some(dec("140")));
    assert_eq!(order.stop_price, Some(dec("141")));
    let trail = order.trailing_stop.as_ref().unwrap();
    assert_eq!(trail.stop_type, Some(TrailingStopType::Percentage));
    assert_eq!(trail.value, Some(dec("0.05")));
    assert_eq!(trail.limit_offset, Some(dec("1")));
    assert_eq!(order.high_watermark, Some(dec("151")));
    assert_eq!(order.open_close_indicator, Some(OpenCloseIndicator::Close));
    assert_eq!(order.filled_quantity, Some(dec("1")));
    assert_eq!(order.average_price, Some(dec("150.105")));
    let leg = &order.legs.as_ref().unwrap()[0];
    assert_eq!(leg.ratio_quantity, Some(dec("100")));
    assert_eq!(order.reject_reason.as_deref(), Some("none"));

    let unfamiliar = &portfolio.orders[1];
    assert_eq!(unfamiliar.order_type, OrderType::Other("PEGGED".into()));
    assert_eq!(unfamiliar.side, OrderSide::Other("BORROW".into()));
    assert_eq!(unfamiliar.status, OrderStatus::Other("DAYDREAMING".into()));
    assert_eq!(unfamiliar.instrument.instrument_type.as_str(), "HOLOGRAM");
}

#[tokio::test]
async fn a_minimal_portfolio_loads() {
    let portfolio = load(json!({
        "accountId": "ACC1",
        "accountType": "BROKERAGE",
        "buyingPower": {
            "cashOnlyBuyingPower": 0.1,
            "buyingPower": 12345678.91,
            "optionsBuyingPower": 0
        },
        "equity": [],
        "positions": [],
        "orders": []
    }))
    .await
    .unwrap();
    assert_eq!(portfolio.buying_power.cash_only_buying_power, dec("0.1"));
    assert_eq!(portfolio.buying_power.buying_power, dec("12345678.91"));
    assert_eq!(portfolio.strategies, None);
    assert_eq!(portfolio.cash, None);
}

#[tokio::test]
async fn a_missing_required_field_is_named() {
    let mut body = portfolio_json();
    body.as_object_mut().unwrap().remove("buyingPower");
    let error = load(body).await.unwrap_err();
    assert!(
        matches!(&error, Error::Decode(message) if message.contains("buyingPower")),
        "{error:?}"
    );
}

#[tokio::test]
async fn a_portfolio_needs_an_account_number() {
    let server = MockServer::start().await;
    let no_account = public_rs::PublicClient::builder("key")
        .base_url(server.uri())
        .build()
        .unwrap();
    for client in [no_account.with_account(" "), no_account] {
        let error = client.get_portfolio().await.unwrap_err();
        assert!(matches!(error, Error::InvalidInput(_)), "{error:?}");
    }
    assert!(server.received_requests().await.unwrap().is_empty());
}

#[tokio::test]
async fn account_numbers_cannot_change_the_address() {
    let server = signed_in_server().await;
    let client = client(&server).with_account("A/../B?x=1");
    client.get_portfolio().await.unwrap_err();
    let requests = server.received_requests().await.unwrap();
    assert_eq!(
        requests.last().unwrap().url.path(),
        "/userapigateway/trading/A%2F..%2FB%3Fx=1/portfolio/v2"
    );
}

#[tokio::test]
async fn compressed_answers_are_requested_and_read() {
    let server = common::signed_in_server().await;
    let gzipped: &[u8] = &[
        31, 139, 8, 0, 0, 0, 0, 0, 2, 255, 171, 86, 74, 76, 78, 206, 47, 205, 43, 41, 86, 178, 138,
        142, 173, 5, 0, 11, 229, 25, 201, 15, 0, 0, 0,
    ];
    let answer = wiremock::ResponseTemplate::new(200)
        .insert_header("content-encoding", "gzip")
        .set_body_bytes(gzipped);
    common::answer(&server, "GET", common::ACCOUNTS, answer).await;
    let accounts = common::client(&server).get_accounts().await.unwrap();
    assert!(accounts.is_empty());
    let requests = server.received_requests().await.unwrap();
    assert!(
        requests
            .iter()
            .all(|r| r.headers["accept-encoding"] == "gzip")
    );
}
