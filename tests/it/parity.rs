//! Compares this crate with recordings of Public's Python SDK, made by
//! `parity/record.py`. Intended differences are listed in `PARITY.md`.

use crate::common;
use std::{collections::BTreeSet, time::Duration};

use chrono::{DateTime, NaiveDate, SubsecRound, TimeDelta, Utc};
use public_rs::{
    Decimal, Instrument, InstrumentType, Uuid, Wait,
    account::*,
    bonds::*,
    chart::*,
    chrono,
    events::{EventSeries, *},
    experimental::{FlattenAndShort, flatten_and_go_short},
    instruments::*,
    options::*,
    orders::*,
    quote::*,
    streaming::*,
};
use rust_decimal::dec;
use serde::{Serialize, de::DeserializeOwned};
use serde_json::{Map, Value, json};
use wiremock::{Mock, Request, matchers::any};

const REQUESTS: &str = include_str!("../fixtures/parity/requests.json");
const ANSWERS: &str = include_str!("../fixtures/parity/answers.json");
const NEEDED_FIELDS: &str = include_str!("../fixtures/parity/needed_fields.json");

const ORDER_ID: &str = "0d2abd8d-3625-4c83-a806-98abf35567cc";
const REPLACE_ID: &str = "7c9e6679-7425-40de-944b-e07fc1f90ae7";
const CALL_190: &str = "AAPL261218C00190000";
const CALL_195: &str = "AAPL261218C00195000";
const PUT_190: &str = "AAPL261218P00190000";
const PUT_185: &str = "AAPL261218P00185000";
const CONTRACT: &str = "KXBTC15M-26DEC23-T100";
const EVENT: &str = "KXBTC15M-26DEC23";

fn id() -> Uuid {
    ORDER_ID.parse().unwrap()
}

fn aapl() -> Instrument {
    Instrument::equity("AAPL")
}

fn btc() -> Instrument {
    Instrument::crypto("BTC")
}

fn date(text: &str) -> NaiveDate {
    text.parse().unwrap()
}

fn time(text: &str) -> Option<DateTime<Utc>> {
    Some(text.parse().unwrap())
}

fn later() -> DateTime<Utc> {
    (Utc::now() + TimeDelta::days(30)).trunc_subsecs(0)
}

fn quantity(value: Decimal) -> OrderSize {
    OrderSize::Quantity(value)
}

fn limit(price: Decimal) -> OrderKind {
    OrderKind::Limit { price }
}

fn buy(size: OrderSize, kind: OrderKind) -> OrderRequest {
    OrderRequest::buy(aapl(), size, kind).with_id(id())
}

fn sell(size: OrderSize, kind: OrderKind) -> OrderRequest {
    OrderRequest::sell(aapl(), size, kind).with_id(id())
}

fn tax_lots() -> Vec<TaxLotChoice> {
    vec![TaxLotChoice {
        tax_lot_id: "lot-1".to_owned(),
        quantity: dec!(2.5),
    }]
}

fn exits(kind: ExitsKind, take_profit: bool, stop_loss: Option<Option<Decimal>>) -> Exits {
    Exits {
        kind,
        take_profit: take_profit.then_some(dec!(250)),
        stop_loss: stop_loss.map(|limit_price| StopLoss {
            stop_price: dec!(200),
            limit_price,
        }),
    }
}

fn covered_call() -> MultiLegOrder {
    let legs = vec![
        Leg::equity("AAPL", OrderSide::Buy, 100),
        Leg::option(CALL_190, OrderSide::Sell, OpenCloseIndicator::Open, 1),
    ];
    MultiLegOrder::new(legs, 2, dec!(185.25)).with_id(id())
}

fn spread(kind: SpreadKind, sell: &str, buy: &str, quantity: u32) -> MultiLegOrder {
    MultiLegOrder::spread(kind, sell, buy, quantity, dec!(2.5))
        .unwrap()
        .with_id(id())
}

fn contract(ask: &str) -> EventContract {
    serde_json::from_value(json!({ "symbol": CONTRACT, "ask": ask })).unwrap()
}

fn hide_later(value: Value, later: &str) -> Value {
    match value {
        Value::String(text) if text == later => json!("<later>"),
        Value::Array(items) => items.into_iter().map(|v| hide_later(v, later)).collect(),
        Value::Object(fields) => fields
            .into_iter()
            .map(|(name, v)| (name, hide_later(v, later)))
            .collect::<Map<_, _>>()
            .into(),
        other => other,
    }
}

fn describe(request: &Request, later: &str) -> Value {
    let mut query: Vec<_> = request.url.query_pairs().into_owned().collect();
    query.sort();
    let body = match request.body.as_slice() {
        [] => Value::Null,
        body => hide_later(serde_json::from_slice(body).unwrap(), later),
    };
    json!({
        "method": request.method.as_str(),
        "path": request.url.path(),
        "query": query,
        "body": body,
    })
}

/// The answers here are all `{}`, so most calls fail after sending. Only what
/// was sent matters.
#[tokio::test]
async fn sends_what_python_sends() {
    let server = common::signed_in_server().await;
    Mock::given(any())
        .respond_with(common::ok(json!({})))
        .with_priority(10)
        .mount(&server)
        .await;
    let client = common::builder(&server).max_retries(0).build().unwrap();
    let recorded: Map<String, Value> = serde_json::from_str(REQUESTS).unwrap();
    let mut compared = BTreeSet::new();
    let later = later();
    let later_text = later.format("%Y-%m-%dT%H:%M:%SZ").to_string();
    let until_later = Expiry::GoodTill(later);

    macro_rules! same {
        ($($name:literal => $call:expr,)+) => {$(
            let before = server.received_requests().await.unwrap().len();
            let result = $call.await;
            let requests = server.received_requests().await.unwrap();
            let sent = requests[before..]
                .iter()
                .find(|request| request.url.path() != common::SIGN_IN)
                .unwrap_or_else(|| panic!("{} sent nothing: {:?}", $name, result.err()));
            assert_eq!(describe(sent, &later_text), recorded[$name], "{}", $name);
            assert!(compared.insert($name.to_owned()), "{} is listed twice", $name);
        )+};
    }

    same! {
        "accounts" => client.get_accounts(),
        "portfolio" => client.get_portfolio(),
        "quotes" => client.get_quotes(&[aapl(), btc()]),
        "instruments" => client.get_all_instruments(&InstrumentFilter::default()),
        "instrument" => client.get_instrument(&Instrument::equity("BRK.B")),
        "bonds" => client.search_bonds(&BondFilter::default()),
        "bond_details" => client.get_bond_details("912810TM0-BOND"),
        "tax_lots" => client.get_unrealized_tax_lots(),
        "tax_lots_symbol" => client.get_unrealized_tax_lots_for_symbol("AAPL", None),
        "tax_lots_symbol_price" => client.get_unrealized_tax_lots_for_symbol("AAPL", Some(dec!(201.5))),
        "tax_lots_csv" => client.get_unrealized_tax_lots_csv(),
        "history" => client.get_history(&HistoryFilter::default()),
        "bars" => client.get_bars(&BarsRequest::new(aapl(), BarPeriod::Day)),
        "event_bars" => client.get_event_contract_bars(EVENT, &EventChartPeriod::Day, &["A-T1", " A-T2 "]),
        "option_expirations" => client.get_option_expirations(&aapl()),
        "option_chain" => client.get_option_chain(&aapl(), date("2026-12-18")),
        "option_greeks" => client.get_option_greeks(&[CALL_190, PUT_190]),
        "option_greek" => client.get_option_greek(CALL_190),
        "event_categories" => client.get_event_categories(),
        "event_summary" => client.get_event_summary(&EventFilter::default()),
        "event_details" => client.get_event_details(EVENT),
        "event_details_short" => client.get_event_details_short(EVENT),
        "settlement" => client.wait_for_settlement(EVENT, None, Wait::up_to(Duration::from_secs(5))),
        "get_order" => client.get_order(ORDER_ID),
        "search_orders" => client.search_orders(&OrderFilter::default()),
        "cancel_order" => client.cancel_order(ORDER_ID),
    }

    let each = vec![
        TradingPermission::BuyAndSell,
        TradingPermission::LiquidationOnly,
    ];
    let start = time("2026-12-01T09:30:00Z");
    let end = time("2026-12-20T16:00:00Z");
    same! {
        "instruments_filtered" => client.get_all_instruments(&InstrumentFilter {
            types: vec![InstrumentType::Equity, InstrumentType::Crypto],
            trading: each.clone(),
            fractional_trading: each.clone(),
            option_trading: each.clone(),
            option_spread_trading: each.clone(),
        }),
        "bonds_filtered" => client.search_bonds(&BondFilter {
            page_number: Some(2),
            page_size: Some(50),
            sort_property: Some("maturityDate".to_owned()),
            sort_direction: Some(SortDirection::Descending),
            issuer: Some("Apple Inc".to_owned()),
            issuer_symbols: vec!["AAPL".to_owned(), "MSFT".to_owned()],
            statuses: vec![BondStatus::Outstanding],
            types: vec![BondType::Corporate, BondType::Treasury],
            treasury_subtypes: vec![TreasurySubtype::Bill],
            ratings: vec![BondRating::AaPlus, BondRating::BbbMinus],
            rating_category: Some(RatingCategory::InvestmentGrade),
            outlooks: vec![BondOutlook::Stable],
            creditwatches: vec![BondCreditwatch::Positive],
            coupon_frequencies: vec![CouponFrequency::SemiAnnual],
            min_coupon: Some(dec!(1.5)),
            max_coupon: Some(dec!(6)),
            min_maturity_date: Some(date("2027-01-01")),
            max_maturity_date: Some(date("2030-01-01")),
            min_current_yield: Some(dec!(2)),
            max_current_yield: Some(dec!(7.25)),
            min_par_value: Some(dec!(1000)),
            max_par_value: Some(dec!(5000)),
            min_liquidity_rating: Some(dec!(1)),
            max_liquidity_rating: Some(dec!(5)),
            liquidity_ratings: vec![dec!(3), dec!(4)],
            callable: Some(false),
            perpetual: Some(false),
            partial_par: Some(true),
        }),
        "history_filtered" => client.get_history(&HistoryFilter {
            start,
            end,
            page_size: Some(25),
            next_token: Some("a+b/c=".to_owned()),
        }),
        "bars_all_options" => client.get_bars(&BarsRequest {
            bar_size: Some(BarSize::OneDay),
            purchase_date: Some(date("2026-01-05")),
            sessions: Some(TradingSessions::AllSessions),
            ipo_date: Some(date("2020-12-10")),
            ..BarsRequest::new(btc(), BarPeriod::SincePurchase)
        }),
        "strategy_quote" => client.get_strategy_quote(
            "AAPL",
            &[Leg::option(CALL_190, OrderSide::Sell, OpenCloseIndicator::Open, 1)],
            Some(&Leg::equity("AAPL", OrderSide::Buy, 100)),
        ),
        "event_summary_filtered" => client.get_event_summary(&EventFilter {
            sort: Some(EventSort::RecentlyAdded),
            category: Some("Crypto".to_owned()),
            subcategory: Some("BTC".to_owned()),
            next_token: Some("next".to_owned()),
            display_resolved_events: Some(true),
            created_within_days: Some(7),
            event_symbols: vec![EVENT.to_owned()],
            frequencies: vec![EventFrequency::OneHour, EventFrequency::OneDay],
            resolution_time_start: start,
            resolution_time_end: end,
        }),
        "current_event" => client.get_current_event(&EventSeries {
            category: Some("Crypto".to_owned()),
            ..EventSeries::new("kxbtc15m", EventFrequency::FifteenMinutes)
        }),
        "search_orders_filtered" => client.search_orders(&OrderFilter {
            status: Some(OrderStatus::Filled),
            created_after: start,
            created_before: end,
            instruments: vec![aapl(), btc()],
            side: Some(OrderSide::Sell),
            open_close_indicator: Some(OpenCloseIndicator::Close),
            security_type: Some(InstrumentType::Equity),
        }),
    }

    let short = |kind| OrderRequest::short(" aapl ", dec!(5), kind).with_id(id());
    same! {
        "estimate_market" => client.estimate_order(&buy(quantity(dec!(10)), OrderKind::Market)),
        "estimate_amount" => client.estimate_order(&buy(OrderSize::Amount(dec!(100.5)), OrderKind::Market)),
        "estimate_everything" => client.estimate_order_what_if(
            &sell(quantity(dec!(2.5)), OrderKind::StopLimit { stop_price: dec!(201.5), limit_price: dec!(200) })
                .expiry(until_later)
                .open_close(OpenCloseIndicator::Close)
                .session(MarketSession::Extended)
                .tax_lots(tax_lots()),
        ),
        "estimate_short" => client.estimate_order(&short(OrderKind::Market)),
        "estimate_multileg" => client.estimate_multileg_order_what_if(
            &covered_call().expiry(until_later).estimate_session(MarketSession::Core),
        ),
        "estimate_event" => client.estimate_order(
            &OrderRequest::buy_event_contract(&contract("0.431"), dec!(10)).unwrap(),
        ),
        "place_market" => client.place_order(&buy(quantity(dec!(10)), OrderKind::Market)),
        "place_amount" => client.place_order(&buy(OrderSize::Amount(dec!(100)), OrderKind::Market)),
        "place_limit_until_later" => client.place_order(
            &buy(quantity(dec!(1)), limit(dec!(227.5)))
                .expiry(until_later)
                .session(MarketSession::TwentyFourHours)
                .use_margin(false),
        ),
        "place_stop" => client.place_order(&sell(quantity(dec!(1)), OrderKind::Stop { stop_price: dec!(200) })),
        "place_stop_limit" => client.place_order(
            &sell(quantity(dec!(1)), OrderKind::StopLimit { stop_price: dec!(200), limit_price: dec!(199) }),
        ),
        "place_market_on_close" => client.place_order(&buy(quantity(dec!(1)), OrderKind::MarketOnClose)),
        "place_limit_on_close" => client.place_order(
            &buy(quantity(dec!(1)), OrderKind::LimitOnClose { price: dec!(200) }),
        ),
        "place_option" => client.place_order(
            &OrderRequest::buy(Instrument::option(CALL_190), quantity(dec!(1)), limit(dec!(2.5)))
                .open_close(OpenCloseIndicator::Open)
                .with_id(id()),
        ),
        "place_coin" => client.place_order(
            &OrderRequest::buy(btc(), quantity(dec!(0.12345)), OrderKind::Market).with_id(id()),
        ),
        "place_event" => client.place_order(
            &OrderRequest::buy(
                Instrument::new(CONTRACT, InstrumentType::EventContract),
                quantity(dec!(2)),
                limit(dec!(0.44)),
            )
            .with_id(id()),
        ),
        "place_tax_lots" => client.place_order(
            &sell(quantity(dec!(2.5)), OrderKind::Market).tax_lots(tax_lots()),
        ),
        "place_bracket" => client.place_order(
            &buy(quantity(dec!(2)), limit(dec!(220)))
                .exits(exits(ExitsKind::Bracket, true, Some(Some(dec!(199.5))))),
        ),
        "place_oco" => client.place_order(
            &sell(quantity(dec!(2)), limit(dec!(250)))
                .exits(exits(ExitsKind::OneCancelsOther, true, Some(None))),
        ),
        "place_oto" => client.place_order(
            &buy(quantity(dec!(2)), OrderKind::Market)
                .exits(exits(ExitsKind::OneTriggersOther, true, None)),
        ),
        "place_short" => client.place_order(&short(limit(dec!(230)))),
        "place_multileg" => client.place_multileg_order(&covered_call().use_margin(true)),
        "buy_event" => client.place_order(
            &OrderRequest::buy_event_contract(&contract("0.43"), dec!(10)).unwrap().with_id(id()),
        ),
        "buy_event_at" => client.place_order(
            &OrderRequest::buy_event_contract_at(CONTRACT, dec!(3), dec!(0.5)).unwrap().with_id(id()),
        ),
        "replace_order" => client.replace_order(
            &ReplaceRequest::new(ORDER_ID, OrderKind::StopLimit { stop_price: dec!(229.5), limit_price: dec!(228) })
                .with_id(REPLACE_ID.parse().unwrap())
                .size(quantity(dec!(3))),
        ),
        "replace_order_amount" => client.replace_order(
            &ReplaceRequest::new(ORDER_ID, OrderKind::Market)
                .with_id(REPLACE_ID.parse().unwrap())
                .size(OrderSize::Amount(dec!(50))),
        ),
        "flatten" => flatten_and_go_short(&client, &FlattenAndShort::new(short(OrderKind::Market))),
    }

    use SpreadKind::{CallCredit, CallDebit, PutCredit, PutDebit};
    same! {
        "estimate_call_credit" => client.estimate_multileg_order(&spread(CallCredit, CALL_190, CALL_195, 1)),
        "estimate_call_debit" => client.estimate_multileg_order(&spread(CallDebit, CALL_195, CALL_190, 1)),
        "estimate_put_credit" => client.estimate_multileg_order(&spread(PutCredit, PUT_190, PUT_185, 1)),
        "estimate_put_debit" => client.estimate_multileg_order(&spread(PutDebit, PUT_185, PUT_190, 1)),
        "place_call_credit" => client.place_multileg_order(&spread(CallCredit, CALL_190, CALL_195, 3)),
        "place_call_debit" => client.place_multileg_order(&spread(CallDebit, CALL_195, CALL_190, 3)),
        "place_put_credit" => client.place_multileg_order(&spread(PutCredit, PUT_190, PUT_185, 3)),
        "place_put_debit" => client.place_multileg_order(&spread(PutDebit, PUT_185, PUT_190, 3).expiry(until_later)),
        "strikes_credit" => client.estimate_multileg_order(
            &MultiLegOrder::spread_from_strikes(
                CallCredit, "AAPL", date("2026-12-18"), dec!(190), dec!(195), 1, dec!(2.5),
            )
            .unwrap(),
        ),
        "strikes_debit" => client.estimate_multileg_order(
            &MultiLegOrder::spread_from_strikes(
                PutDebit, "AAPL", date("2026-12-18"), dec!(185.5), dec!(190), 1, dec!(3),
            )
            .unwrap(),
        ),
    }

    let all: BTreeSet<_> = recorded.keys().cloned().collect();
    assert_eq!(compared, all, "every recorded case must be compared");
}

/// Loads an answer that has every field Python knows, writes it back, and
/// reports anything that went missing.
fn missing<T: DeserializeOwned + Serialize>(name: &str, answers: &mut Map<String, Value>) {
    let variants = answers.remove(name).unwrap_or_else(|| panic!("no {name}"));
    for variant in variants.as_array().unwrap() {
        let loaded: T = serde_json::from_value(variant.clone())
            .unwrap_or_else(|error| panic!("{name}: {error}"));
        compare(name, variant, &serde_json::to_value(loaded).unwrap());
    }
}

fn compare(at: &str, python: &Value, rust: &Value) {
    match (python, rust) {
        (Value::Object(python), Value::Object(rust)) => {
            for (name, value) in python {
                let at = format!("{at}.{name}");
                let found = rust.get(name).unwrap_or_else(|| panic!("{at} was lost"));
                compare(&at, value, found);
            }
        }
        (Value::Array(python), Value::Array(rust)) => {
            assert_eq!(python.len(), rust.len(), "{at}");
            for (python, rust) in python.iter().zip(rust) {
                compare(at, python, rust);
            }
        }
        _ => assert_eq!(plain(python), plain(rust), "{at}"),
    }
}

fn plain(value: &Value) -> String {
    match value {
        Value::String(text) => text.clone(),
        other => other.to_string(),
    }
}

/// Calls a macro with every type of answer.
macro_rules! with_answer_types {
    ($then:ident) => {
        $then! {
            Account Portfolio Quote TaxLotSummary TaxLotDetails TaxLotFile HistoryPage
            InstrumentInfo BondPage Bond OptionExpirations OptionChain OptionGreeks
            StrategyQuote Bars EventCharts EventCategory EventPage EventDetails
            OrderEstimate MultiLegEstimate Order LiveOrder LiveTrade
        }
    };
}

#[test]
fn reads_every_field_python_reads() {
    let mut answers: Map<String, Value> = serde_json::from_str(ANSWERS).unwrap();
    macro_rules! check {
        ($($type:ident)+) => { $(missing::<$type>(stringify!($type), &mut answers);)+ };
    }
    with_answer_types!(check);
    assert!(answers.is_empty(), "not compared: {:?}", answers.keys());
}

fn places(value: &Value, at: &str, found: &mut Vec<String>) {
    let items: Vec<(String, &Value)> = match value {
        Value::Object(fields) => fields.iter().map(|(k, v)| (k.clone(), v)).collect(),
        Value::Array(items) => (0..).map(|i: usize| i.to_string()).zip(items).collect(),
        _ => return,
    };
    for (key, item) in items {
        let at = format!("{at}/{key}");
        places(item, &at, found);
        found.push(at);
    }
}

/// Takes away one field at a time, and lists where this crate and Python
/// disagree on whether the answer can still be read.
fn disagreements<T: DeserializeOwned>(name: &str, answer: &Value, needed: &Value) -> Vec<String> {
    let mut all = Vec::new();
    places(answer, "", &mut all);
    let mut found = Vec::new();
    for place in &all {
        let (holder, key) = place.rsplit_once('/').unwrap();
        for how in ["missing", "null"] {
            let mut answer = answer.clone();
            match (how, answer.pointer_mut(holder).unwrap()) {
                ("missing", Value::Object(fields)) => drop(fields.remove(key)),
                ("missing", _) => continue,
                _ => *answer.pointer_mut(place).unwrap() = Value::Null,
            }
            let python_refuses = needed[how].as_array().unwrap().contains(&json!(place));
            let rust_refuses = serde_json::from_value::<T>(answer).is_err();
            if python_refuses != rust_refuses {
                let who = if rust_refuses { "Rust" } else { "Python" };
                found.push(format!("{who} refuses {name}{place} {how}"));
            }
        }
    }
    found
}

#[test]
fn copes_with_the_same_missing_fields_as_python() {
    let answers: Value = serde_json::from_str(ANSWERS).unwrap();
    let needed: Value = serde_json::from_str(NEEDED_FIELDS).unwrap();
    let mut found = BTreeSet::new();
    macro_rules! check {
        ($($type:ident)+) => { $({
            let name = stringify!($type);
            let variants = answers[name].as_array().unwrap();
            for (answer, needed) in variants.iter().zip(needed[name].as_array().unwrap()) {
                found.extend(disagreements::<$type>(name, answer, needed));
            }
        })+ };
    }
    with_answer_types!(check);
    let on_purpose = [
        "Python refuses Order/expiration/timeInForce missing",
        "Python refuses Order/expiration/timeInForce null",
        "Python refuses Portfolio/orders/0/expiration/timeInForce missing",
        "Python refuses Portfolio/orders/0/expiration/timeInForce null",
        "Rust refuses EventCategory/eventFrequency/frequencies/0 null",
        "Rust refuses LiveOrder/status null",
        "Rust refuses LiveTrade/status null",
        "Rust refuses Order/status null",
        "Rust refuses Portfolio/orders/0/status null",
    ];
    assert_eq!(found, on_purpose.map(str::to_owned).into());
}
