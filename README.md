# Public-rs

![Version](https://img.shields.io/badge/version-0.1.0-brightgreen?style=flat-square)
![Rust](https://img.shields.io/badge/rust-1.85%2B-blue?style=flat-square)
![License](https://img.shields.io/badge/license-Apache%202.0-green?style=flat-square)

An unofficial Rust library for the Public.com brokerage API. With your own
secret key, it reads your accounts, prices, charts, options, bonds and
prediction markets, places and follows orders, and gets live updates.

It is not made or supported by [Public.com](https://public.com/api/docs). It does
what Public's own Python SDK does with a secret key, and
[PARITY.md](PARITY.md) lists what works differently.

> **Placing orders spends real money, and has only been tested against a fake
> server so far.** Reading accounts, holdings and prices, estimating an order and
> opening the live connection have been tried with a real account. Start with a
> very small order that you check in the Public app.

## Contents

- [Installation](#installation)
- [Quick start](#quick-start)
- [Run the examples](#run-the-examples)
- [Set up the client](#set-up-the-client)
- [Accounts](#accounts): holdings, history and tax lots
- [Market data](#market-data): prices, instruments, bonds and charts
- [Options](#options): dates, contracts, Greeks and symbols
- [Prediction markets](#prediction-markets): events, contracts and results
- [Orders](#orders): estimate, place, follow, cancel and replace
- [Watch prices](#watch-prices)
- [Live order updates](#live-order-updates)
- [Errors](#errors)
- [Good to know](#good-to-know)
- [Development](#development)
- [License](#license)

## Installation

The library is async, so you also need [Tokio](https://tokio.rs):

```text
cargo add public-rs
cargo add tokio --features macros,rt-multi-thread
```

It needs Rust 1.85 or newer. `Decimal`, `Uuid` and `chrono` come with it, as
`public_rs::Decimal`, `public_rs::Uuid` and `public_rs::chrono`.

## Quick start

Create a secret key in Public's API settings, then:

```rust,no_run
use public_rs::{Instrument, PublicClient};

#[tokio::main]
async fn main() -> public_rs::Result<()> {
    let client = PublicClient::new("your secret key", "your account number")?;

    let portfolio = client.get_portfolio().await?;
    println!("You hold {} things", portfolio.positions.len());

    for quote in client.get_quotes(&[Instrument::equity("AAPL")]).await? {
        if let Some(price) = quote.last {
            println!("{} is at ${price}", quote.instrument.symbol);
        }
    }
    Ok(())
}
```

Keep the key out of your code in a real program. The examples below read it from
a file that Git ignores.

Most examples from here on are functions that take a client. Paste one into your
program and call it, such as `show_accounts(&client).await?`.

## Run the examples

1. Copy `.env.example` to `.env` and paste your key after
   `PUBLIC_API_SECRET_KEY=`. Git ignores `.env`, so the key stays on your
   computer.
2. Run `cargo run --example look_around`.

It lists your accounts, then shows the first one's holdings and the price of
Apple. To use another account, fill in `PUBLIC_ACCOUNT_ID`.

| Example | What it does | Uses real money? |
|---|---|---|
| `look_around` | Lists accounts, holdings and a price | No |
| `apple_options` | Watches the Apple call about $1 above the price | No |
| `watch_prices` | Prints prices as they change | No |
| `estimate_order` | Shows what one Apple share would cost | No |
| `live_updates` | Prints your order changes as they happen | No |
| `place_order` | Shows the cost, asks you, then buys | **Yes** |

## Set up the client

`PublicClient::new` takes a key and an account number, and uses the usual
settings. To change a setting, use `builder`:

```rust
use std::time::Duration;

use public_rs::PublicClient;

fn build_client(secret: String) -> public_rs::Result<PublicClient> {
    PublicClient::builder(secret)
        .account_id("your account number")
        .token_minutes(60)
        .timeout(Duration::from_secs(10))
        .max_retries(5)
        .retry_delay(Duration::from_millis(500))
        .build()
}
```

| Setting | Meaning | Default |
|---|---|---|
| `account_id` | The account to use | None |
| `token_minutes` | How long each sign-in lasts, from 5 to 1440 | 15 |
| `timeout` | The longest one try may take | 30 seconds |
| `max_retries` | Extra tries after a temporary failure | 3 |
| `retry_delay` | The wait before the first retry; it doubles each time | 0.3 seconds |
| `base_url` | Where to send requests, for testing with a fake server | Public |

Signing in is automatic. The library swaps your key for a temporary access token,
reuses it, and gets a new one when needed. Building a client sends nothing.

### Find your account number

`get_accounts` works without an account number. `with_account` then gives you a
client for one account that shares the same sign-in.

```rust
use public_rs::PublicClient;

async fn first_account(secret: String) -> public_rs::Result<Option<PublicClient>> {
    let client = PublicClient::builder(secret).build()?;
    let accounts = client.get_accounts().await?;
    Ok(accounts.first().map(|account| client.with_account(&account.account_id)))
}
```

### Ask for several things at once

One client can do many things at the same time, and cloning it is cheap:

```rust
use public_rs::{Instrument, PublicClient};

async fn both_at_once(client: &PublicClient) -> public_rs::Result<()> {
    let apple = [Instrument::equity("AAPL")];
    let (portfolio, quotes) =
        tokio::try_join!(client.get_portfolio(), client.get_quotes(&apple))?;
    println!("{} holdings, {} prices", portfolio.positions.len(), quotes.len());
    Ok(())
}
```

## Accounts

### List accounts

```rust
use public_rs::PublicClient;

async fn show_accounts(client: &PublicClient) -> public_rs::Result<()> {
    for account in client.get_accounts().await? {
        println!("{} is a {} account", account.account_id, account.account_type);
        println!("  options level: {:?}", account.options_level);
    }
    Ok(())
}
```

### See your holdings

`get_portfolio` returns your holdings, open orders and buying power (how much you
can spend). Public's Python SDK says it works only for non-IRA accounts.

```rust
use public_rs::PublicClient;

async fn show_portfolio(client: &PublicClient) -> public_rs::Result<()> {
    let portfolio = client.get_portfolio().await?;
    println!("You can spend ${}", portfolio.buying_power.buying_power);

    for position in &portfolio.positions {
        println!(
            "{} of {}, worth {:?}",
            position.quantity, position.instrument.symbol, position.current_value
        );
        if let Some(cost) = &position.cost_basis {
            println!("  gain since buying: {:?}", cost.gain_value);
        }
    }
    println!("{} open orders", portfolio.orders.len());
    Ok(())
}
```

`portfolio.strategies` holds options you own as a group, such as a spread. It is
`None` when Public doesn't support that for your account.

### See past activity

`get_history` returns trades, deposits, dividends and more, one page at a time.
Put `next_token` back in the filter to get the next page:

```rust
use public_rs::{
    PublicClient,
    account::HistoryFilter,
    chrono::{TimeDelta, Utc},
};

async fn last_month(client: &PublicClient) -> public_rs::Result<()> {
    let mut filter = HistoryFilter {
        start: Some(Utc::now() - TimeDelta::days(30)),
        page_size: Some(50),
        ..HistoryFilter::default()
    };
    loop {
        let page = client.get_history(&filter).await?;
        for item in &page.transactions {
            println!("{} {} {:?}", item.timestamp, item.transaction_type, item.net_amount);
        }
        match page.next_token {
            Some(token) if !token.is_empty() => filter.next_token = Some(token),
            _ => return Ok(()),
        }
    }
}
```

### See your tax lots

A tax lot is a group of shares you bought together. If you bought 5 Apple shares
in January and 3 in June, you have two lots. These are gains and losses on things
you **still hold**, added up by symbol:

```rust
use public_rs::PublicClient;

async fn show_gains(client: &PublicClient) -> public_rs::Result<()> {
    let summary = client.get_unrealized_tax_lots().await?;
    println!("Total on {}: ${}", summary.as_of, summary.total_profit_loss);
    for group in &summary.lots {
        println!("{}: ${}", group.symbol, group.gain_loss);
    }
    Ok(())
}
```

For each lot of one symbol, use `get_unrealized_tax_lots_for_symbol`. Pass a price
to see what the gain would be at that price:

```rust
use public_rs::PublicClient;

async fn apple_lots_at_300(client: &PublicClient) -> public_rs::Result<()> {
    let details = client
        .get_unrealized_tax_lots_for_symbol("AAPL", Some(300.into()))
        .await?;
    for lot in details.lots.unwrap_or_default() {
        println!("{} bought on {}: ${}", lot.quantity, lot.open_date, lot.gain_loss);
    }
    Ok(())
}
```

`get_unrealized_tax_lots_csv` returns the same thing as a spreadsheet file. The
file is packed as base64 text, so unpack it with a crate such as `base64`:

```rust
use public_rs::PublicClient;

async fn download_lots(client: &PublicClient) -> public_rs::Result<()> {
    let file = client.get_unrealized_tax_lots_csv().await?;
    println!("Got {:?}", file.file_name);
    let _packed: Option<String> = file.base64_data;
    Ok(())
}
```

## Market data

An `Instrument` is a symbol and what kind of thing it is:

| Kind | How to write it |
|---|---|
| Stock or fund | `Instrument::equity("AAPL")` |
| Coin | `Instrument::crypto("BTC")` |
| Option | `Instrument::option("AAPL270115C00270000")` |
| Index | `Instrument::index("SPX")` |
| Anything else | `Instrument::new(symbol, InstrumentType::Bond)` |

### Get prices

```rust
use public_rs::{Instrument, PublicClient};

async fn show_prices(client: &PublicClient) -> public_rs::Result<()> {
    let wanted = [Instrument::equity("AAPL"), Instrument::crypto("BTC")];
    for quote in client.get_quotes(&wanted).await? {
        println!(
            "{}: last {:?}, bid {:?}, ask {:?}",
            quote.instrument.symbol, quote.last, quote.bid, quote.ask
        );
    }
    Ok(())
}
```

The bid is the most a buyer is offering. The ask is the least a seller will
accept. A price Public doesn't have is `None`, never zero.

### Look up one instrument

This tells you what you're allowed to do with something, such as trade parts of a
share or sell it short:

```rust
use public_rs::{Instrument, PublicClient, instruments::TradingPermission};

async fn check_apple(client: &PublicClient) -> public_rs::Result<()> {
    let info = client.get_instrument(&Instrument::equity("AAPL")).await?;
    if info.fractional_trading == TradingPermission::BuyAndSell {
        println!("You can buy part of a share");
    }
    println!("Short selling: {:?}", info.shorting_availability);
    Ok(())
}
```

### List what can be traded

Empty lists in the filter mean "no limit".

```rust
use public_rs::{
    InstrumentType, PublicClient,
    instruments::{InstrumentFilter, TradingPermission},
};

async fn list_coins(client: &PublicClient) -> public_rs::Result<()> {
    let filter = InstrumentFilter {
        types: vec![InstrumentType::Crypto],
        trading: vec![TradingPermission::BuyAndSell],
        ..InstrumentFilter::default()
    };
    for info in client.get_all_instruments(&filter).await? {
        println!("{}", info.instrument.symbol);
    }
    Ok(())
}
```

### Search bonds

```rust
use public_rs::{
    PublicClient,
    bonds::{BondFilter, BondType, RatingCategory},
};

async fn safer_company_bonds(client: &PublicClient) -> public_rs::Result<()> {
    let filter = BondFilter {
        types: vec![BondType::Corporate],
        rating_category: Some(RatingCategory::InvestmentGrade),
        min_current_yield: Some(5.into()),
        page_size: Some(20),
        ..BondFilter::default()
    };
    let page = client.search_bonds(&filter).await?;
    println!("Found {:?}", page.total_elements);
    for bond in &page.content {
        println!("{:?}: pays {:?}, ends {:?}", bond.issuer, bond.current_yield, bond.maturity_date);
    }
    Ok(())
}
```

The first page is number 0. Set `page_number` to get the others.

### Get one bond

```rust
use public_rs::PublicClient;

async fn show_bond(client: &PublicClient) -> public_rs::Result<()> {
    let bond = client.get_bond_details("912810TM0-BOND").await?;
    println!("{:?} at {:?}", bond.description, bond.current_price);
    Ok(())
}
```

### Get a price chart

Each bar covers a stretch of time and has the first, highest, lowest and last
price in it.

```rust
use public_rs::{
    Instrument, PublicClient,
    chart::{BarPeriod, BarSize, BarsRequest},
};

async fn apple_this_week(client: &PublicClient) -> public_rs::Result<()> {
    let request = BarsRequest {
        bar_size: Some(BarSize::ThirtyMinutes),
        ..BarsRequest::new(Instrument::equity("AAPL"), BarPeriod::Week)
    };
    let chart = client.get_bars(&request).await?;
    for bar in &chart.regular_market.bars {
        println!("{}: {} to {}", bar.timestamp, bar.open, bar.close);
    }
    Ok(())
}
```

Charts exist for stocks, coins, options, indexes and event contracts. Leave
`bar_size` out and Public picks one.

- **Periods:** `Day`, `Week`, `Month`, `Quarter`, `HalfYear`, `Year`,
  `FiveYears`, `TenYears`, `All`, `YearToDate`, `SincePurchase`.
- **Bar sizes:** `OneMinute`, `FiveMinutes`, `TenMinutes`, `FifteenMinutes`,
  `ThirtyMinutes`, `OneHour`, `OneDay`, `OneWeek`, `OneMonth`, `ThreeMonths`,
  `SixMonths`, `OneYear`.

#### Choose the trading hours

A one-day stock chart can include trading outside normal hours. All times are New
York time.

| `TradingSessions` | Hours |
|---|---|
| `RegularHours` | 9:30 AM to 4 PM |
| `RegularAndExtendedHours` | 4 AM to 8 PM; used when you leave it out |
| `AllSessions` | Midnight to midnight |

```rust
use public_rs::{
    Instrument, PublicClient,
    chart::{BarPeriod, BarsRequest, TradingSessions},
};

async fn apple_overnight(client: &PublicClient) -> public_rs::Result<()> {
    let request = BarsRequest {
        sessions: Some(TradingSessions::AllSessions),
        ..BarsRequest::new(Instrument::equity("AAPL"), BarPeriod::Day)
    };
    let chart = client.get_bars(&request).await?;
    println!("Before the market opened: {} bars", chart.pre_market.bars.len());
    if let Some(night) = chart.pre_market_overnight {
        println!("Midnight to 4 AM: {} bars", night.bars.len());
    }
    if let Some(close) = chart.last_regular_trading_session_close {
        println!("Closed at ${} on {}", close.close, close.close_date);
    }
    Ok(())
}
```

#### Chart since you bought

`SincePurchase` needs the date you bought:

```rust
use public_rs::{
    Instrument, PublicClient,
    chart::{BarPeriod, BarsRequest},
    chrono::NaiveDate,
};

async fn since_i_bought(client: &PublicClient) -> public_rs::Result<()> {
    let request = BarsRequest {
        purchase_date: NaiveDate::from_ymd_opt(2026, 3, 2),
        ..BarsRequest::new(Instrument::equity("AAPL"), BarPeriod::SincePurchase)
    };
    let chart = client.get_bars(&request).await?;
    println!("Up or down: {:?}", chart.total_gain_loss);
    Ok(())
}
```

#### Chart a newly listed stock

If a stock is younger than the chart, pass `ipo_date`, the day it first traded.
Public then uses smaller bars, and `leading_fill` describes the flat part to draw
before the first real price. It isn't used for `Day` charts.

```rust
use public_rs::{
    Instrument, PublicClient,
    chart::{BarPeriod, BarsRequest},
    chrono::NaiveDate,
};

async fn young_stock(client: &PublicClient) -> public_rs::Result<()> {
    let request = BarsRequest {
        ipo_date: NaiveDate::from_ymd_opt(2026, 7, 20),
        ..BarsRequest::new(Instrument::equity("NEWCO"), BarPeriod::Year)
    };
    let chart = client.get_bars(&request).await?;
    if let Some(fill) = chart.leading_fill {
        println!("Draw {} flat bars at ${}", fill.count, fill.value);
    }
    Ok(())
}
```

## Options

An option is a contract to buy or sell a stock at a set price until a certain
date. A **call** is the right to buy, and a **put** is the right to sell. The set
price is the **strike**. One contract normally covers 100 shares, and its price is
per share, so an ask of $1.02 costs about $102.

### List the end dates

```rust
use public_rs::{Instrument, PublicClient};

async fn show_dates(client: &PublicClient) -> public_rs::Result<()> {
    let apple = Instrument::equity("AAPL");
    for date in client.get_option_expirations(&apple).await?.expirations {
        println!("{date}");
    }
    Ok(())
}
```

### Get every option for one date

```rust
use public_rs::{Instrument, PublicClient, chrono::NaiveDate};

async fn show_calls(client: &PublicClient, date: NaiveDate) -> public_rs::Result<()> {
    let chain = client.get_option_chain(&Instrument::equity("AAPL"), date).await?;
    for call in &chain.calls {
        if let Some(details) = &call.option_details {
            println!("${} strike: bid {:?}, ask {:?}", details.strike_price, call.bid, call.ask);
        }
    }
    println!("and {} puts", chain.puts.len());
    Ok(())
}
```

To follow one contract's price, see [Watch prices](#watch-prices), or run
`cargo run --example apple_options`.

### Get the Greeks

The Greeks say how an option's price should react when something changes. A delta
of 0.40 means the option gains about $0.40 when the stock rises $1. Public may not
have them for contracts that rarely trade.

```rust
use public_rs::PublicClient;

async fn show_greeks(client: &PublicClient) -> public_rs::Result<()> {
    let option = client.get_option_greek("AAPL270115C00270000").await?;
    match option.greeks {
        Some(greeks) => println!("delta {:?}, theta {:?}", greeks.delta, greeks.theta),
        None => println!("No Greeks for this contract"),
    }
    Ok(())
}
```

For up to 250 contracts at once, use `get_option_greeks`:

```rust
use public_rs::PublicClient;

async fn show_many_greeks(client: &PublicClient) -> public_rs::Result<()> {
    let symbols = ["AAPL270115C00270000", "AAPL270115P00270000"];
    for option in client.get_option_greeks(&symbols).await? {
        let volatility = option.greeks.and_then(|greeks| greeks.implied_volatility);
        println!("{}: {volatility:?}", option.symbol);
    }
    Ok(())
}
```

### Read and write option symbols

`AAPL270115C00270000` means Apple, 15 January 2027, call, $270. `OptionSymbol`
takes a symbol apart and puts it together:

```rust
use public_rs::{
    chrono::NaiveDate,
    options::{OptionSymbol, OptionType},
};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let option: OptionSymbol = "AAPL270115C00270000".parse()?;
    assert_eq!(option.root, "AAPL");
    assert_eq!(option.option_type, OptionType::Call);
    assert_eq!(option.strike, 270.into());

    let date = NaiveDate::from_ymd_opt(2027, 1, 15).ok_or("not a date")?;
    let same = OptionSymbol::new("AAPL", date, OptionType::Call, 270.into())?;
    assert_eq!(same.to_string(), "AAPL270115C00270000");
    Ok(())
}
```

### Get the price of a combination

This prices several options as one. Here, buying the $270 call and selling the
$280 call:

```rust
use public_rs::{
    PublicClient,
    orders::{Leg, OpenCloseIndicator, OrderSide},
};

async fn price_spread(client: &PublicClient) -> public_rs::Result<()> {
    let legs = [
        Leg::option("AAPL270115C00270000", OrderSide::Buy, OpenCloseIndicator::Open, 1),
        Leg::option("AAPL270115C00280000", OrderSide::Sell, OpenCloseIndicator::Open, 1),
    ];
    let quote = client.get_strategy_quote("AAPL", &legs, None).await?;
    println!("{}: bid {}, ask {}", quote.strategy_name, quote.bid, quote.ask);
    Ok(())
}
```

If the combination includes shares, pass `Some(&Leg::equity("AAPL", side, 100))`
instead of `None`.

## Prediction markets

An event is a question, such as "Will Bitcoin be above $82,438 at 1:45 PM?". Each
possible outcome has a YES and a NO contract. Prices run from $0 to $1, so a YES
price of $0.60 means the market sees about a 60% chance.

### List categories

```rust
use public_rs::PublicClient;

async fn show_categories(client: &PublicClient) -> public_rs::Result<()> {
    for category in client.get_event_categories().await? {
        println!("{}: {:?}", category.category, category.subcategories);
    }
    Ok(())
}
```

### List events

You get up to 100 at a time, most traded first. Put `next_token` back in the
filter for the next page, as in [See past activity](#see-past-activity).

```rust
use public_rs::{
    PublicClient,
    events::{EventFilter, EventFrequency, EventSort},
};

async fn events_ending_soon(client: &PublicClient) -> public_rs::Result<()> {
    let filter = EventFilter {
        sort: Some(EventSort::Expiration),
        category: Some("Economics".to_owned()),
        display_resolved_events: Some(false),
        frequencies: vec![EventFrequency::OneMonth],
        ..EventFilter::default()
    };
    for event in client.get_event_summary(&filter).await?.content {
        println!("{}: {:?}", event.event_symbol, event.title);
    }
    Ok(())
}
```

Filtering by `event_symbols` or by time also needs `frequencies`. Use
`vec![EventFrequency::All]` for no limit.

### Get one event with prices

```rust
use public_rs::PublicClient;

async fn show_event(client: &PublicClient) -> public_rs::Result<()> {
    let event = client.get_event_details("KALSHI.KXBALANCESHEET-EO26").await?;
    println!("{:?}", event.title);
    for outcome in &event.outcomes {
        let yes = outcome.yes().and_then(|contract| contract.ask);
        let no = outcome.no().and_then(|contract| contract.ask);
        println!("{:?}: YES costs {yes:?}, NO costs {no:?}", outcome.title);
    }
    Ok(())
}
```

`get_event_details_short` returns at most 8 outcomes, which is less to read when
an event has many:

```rust
use public_rs::PublicClient;

async fn show_event_briefly(client: &PublicClient) -> public_rs::Result<()> {
    let event = client.get_event_details_short("KALSHI.KXBALANCESHEET-EO26").await?;
    println!("Showing {} of {:?}", event.outcomes.len(), event.outcome_count);
    Ok(())
}
```

### Chart event contracts

Ask for 1 to 8 contracts of one event. The event ID ends in `-EVENT` here, and
contracts end in `-EVENTCONTRACT`.

```rust
use public_rs::{PublicClient, events::EventChartPeriod};

async fn chart_event(client: &PublicClient) -> public_rs::Result<()> {
    let answer = client
        .get_event_contract_bars(
            "KALSHI.KXBALANCESHEET-EO26-EVENT",
            &EventChartPeriod::Week,
            &["KALSHI.KXBALANCESHEET-EO26-6.6.Y-EVENTCONTRACT"],
        )
        .await?;
    for chart in &answer.charts {
        println!("{}: {} bars", chart.symbol, chart.bars.len());
    }
    Ok(())
}
```

A contract without data is left out. Charts can start at different times, so match
them by `timestamp`, not by position.

### Trade a repeating event

Some events repeat, such as the 15-minute Bitcoin market `KXBTC15M`. This finds the
one that is open now, buys YES, and waits for the result. **It places a real
order.**

```rust
use std::time::Duration;

use public_rs::{
    PublicClient, Wait,
    events::{EventFrequency, EventSeries},
    orders::OrderRequest,
};

async fn bet_on_bitcoin(client: &PublicClient) -> public_rs::Result<()> {
    let series = EventSeries::new("KXBTC15M", EventFrequency::FifteenMinutes);
    let five_minutes = Wait::up_to(Duration::from_secs(300));
    let event = client.wait_for_current_event(&series, five_minutes).await?;

    let details = client.get_event_details(&event.event_symbol).await?;
    let Some(outcome) = details.only_outcome().filter(|outcome| outcome.is_tradable()) else {
        return Ok(());
    };
    let Some(yes) = outcome.yes() else {
        return Ok(());
    };

    let order = OrderRequest::buy_event_contract(yes, 1.into())?;
    println!("Would cost {:?}", client.estimate_order(&order).await?.estimated_cost);
    let placed = client.place_order(&order).await?;
    placed.wait_for_fill(Wait::up_to(outcome.time_left().unwrap_or_default())).await?;

    let half_an_hour = Wait::up_to(Duration::from_secs(1800));
    let result = client.wait_for_settlement(&event.event_symbol, None, half_an_hour).await?;
    println!("Did YES win? {:?}", result.won(&yes.symbol));
    Ok(())
}
```

- `buy_event_contract` offers the current asking price, rounded up to a whole cent.
  To choose the most you'll pay, use `buy_event_contract_at(symbol, quantity, price)`
  with a price from $0.01 to $0.99.
- If the order doesn't fill in time, `wait_for_fill` returns an error but doesn't
  cancel the order.
- For an event with several outcomes, pass `Some(outcome_id)` to
  `wait_for_settlement`.

To check once without waiting, use `get_current_event`. It returns `None` when
nothing is open:

```rust
use public_rs::{
    PublicClient,
    events::{EventFrequency, EventSeries},
};

async fn is_one_open(client: &PublicClient) -> public_rs::Result<()> {
    let series = EventSeries {
        category: Some("Crypto".to_owned()),
        ..EventSeries::new("KXBTC15M", EventFrequency::FifteenMinutes)
    };
    match client.get_current_event(&series).await? {
        Some(event) => println!("{} closes at {:?}", event.event_symbol, event.resolution_time),
        None => println!("Nothing open right now"),
    }
    Ok(())
}
```

## Orders

Building an order sends nothing. You can see the cost first with
`estimate_order`, and only `place_order` spends money.

### Build an order

An order needs a thing, a size and a kind:

```rust
use public_rs::{
    Decimal, Instrument,
    orders::{OrderKind, OrderRequest, OrderSize},
};

let one_share = OrderRequest::buy(
    Instrument::equity("AAPL"),
    OrderSize::Quantity(1.into()),
    OrderKind::Limit { price: Decimal::new(22750, 2) },
);

let fifty_dollars = OrderRequest::buy(
    Instrument::crypto("BTC"),
    OrderSize::Amount(50.into()),
    OrderKind::Market,
);
```

`Decimal::new(22750, 2)` is 227.50: the number, then how many digits come after the
point. Whole numbers can be written `200.into()`.

| `OrderKind` | Meaning |
|---|---|
| `Market` | Trade now at whatever the price is |
| `Limit { price }` | Trade only at this price or better |
| `Stop { stop_price }` | Become a market order once the price reaches this |
| `StopLimit { stop_price, limit_price }` | Become a limit order once the price reaches this |
| `MarketOnClose` | Trade in the day's closing auction |
| `LimitOnClose { price }` | Same, at this price or better |

Add extra settings one after another:

```rust
use public_rs::{
    Instrument,
    chrono::{TimeDelta, Utc},
    orders::{Expiry, MarketSession, OrderKind, OrderRequest, OrderSize},
};

let order = OrderRequest::buy(
    Instrument::equity("AAPL"),
    OrderSize::Quantity(1.into()),
    OrderKind::Limit { price: 200.into() },
)
.expiry(Expiry::GoodTill(Utc::now() + TimeDelta::days(30)))
.session(MarketSession::Extended)
.use_margin(false);
```

| Setting | Meaning |
|---|---|
| `expiry` | `Day` (the default), or `GoodTill` a moment at most 90 days away |
| `session` | `Core` is 9:30 AM to 4 PM New York time, `Extended` adds 4 AM to 8 PM, and `TwentyFourHours` adds nights. Stocks only |
| `use_margin` | `false` spends only cash, never borrowed money |
| `open_close` | Whether an option order opens or closes a position |
| `tax_lots` | Which shares to sell |
| `exits` | Orders that close the position automatically |
| `with_id` | Your own order ID instead of a random one |

### Estimate the cost

```rust
use public_rs::{PublicClient, orders::OrderRequest};

async fn show_cost(client: &PublicClient, order: &OrderRequest) -> public_rs::Result<()> {
    let estimate = client.estimate_order(order).await?;
    println!("Total: {:?}", estimate.estimated_cost);
    println!("Commission: {:?}", estimate.estimated_commission);
    Ok(())
}
```

`estimate_order` also checks that your account could place the order. To see the
cost even if you can't afford it, use `estimate_order_what_if`:

```rust
use public_rs::{PublicClient, orders::OrderRequest};

async fn dream(client: &PublicClient, order: &OrderRequest) -> public_rs::Result<()> {
    let estimate = client.estimate_order_what_if(order).await?;
    println!("It would cost {:?}", estimate.estimated_cost);
    Ok(())
}
```

### Place an order

```rust
use std::time::Duration;

use public_rs::{
    Error, Instrument, PublicClient, Wait,
    orders::{OrderKind, OrderRequest, OrderSize},
};

async fn buy_apple(client: &PublicClient) -> public_rs::Result<()> {
    let order = OrderRequest::buy(
        Instrument::equity("AAPL"),
        OrderSize::Quantity(1.into()),
        OrderKind::Limit { price: 200.into() },
    );
    match client.place_order(&order).await {
        Ok(placed) => {
            let filled = placed.wait_for_fill(Wait::up_to(Duration::from_secs(60))).await?;
            println!("Bought at {:?}", filled.average_price);
        }
        Err(Error::Unconfirmed { id, .. }) => println!("Order {id} may exist. Look it up!"),
        Err(error) => println!("No order was placed: {error}"),
    }
    Ok(())
}
```

Success means Public received the order, not that it filled.

#### If the connection drops

If the connection drops while you place an order, nobody can tell right away
whether Public got it. You then get `Error::Unconfirmed` with the order's ID.

- Look it up with `get_order`. A new order can be "not found" for a few seconds,
  so check again before deciding it doesn't exist.
- Sending the **same** `order` value again is meant to be safe: it carries the
  same ID, and Public says it ignores repeats.
- Don't build a **new** order until you know. That one could buy twice.

### Buy an option

Option orders must say whether they open or close a position:

```rust
use public_rs::{
    Decimal, Instrument,
    orders::{OpenCloseIndicator, OrderKind, OrderRequest, OrderSize},
};

let order = OrderRequest::buy(
    Instrument::option("AAPL270115C00270000"),
    OrderSize::Quantity(1.into()),
    OrderKind::Limit { price: Decimal::new(105, 2) },
)
.open_close(OpenCloseIndicator::Open);
```

This offers $1.05 per share, about $105 for the contract. To sell it later, use
`OrderRequest::sell` with `OpenCloseIndicator::Close`.

### Close a position automatically

`exits` adds orders that sell for you. This buys at $200, then sells at $220 for a
gain or at $190 to limit the loss:

```rust
use public_rs::{
    Instrument,
    orders::{Exits, ExitsKind, OrderKind, OrderRequest, OrderSize, StopLoss},
};

let order = OrderRequest::buy(
    Instrument::equity("AAPL"),
    OrderSize::Quantity(1.into()),
    OrderKind::Limit { price: 200.into() },
)
.exits(Exits {
    kind: ExitsKind::Bracket,
    take_profit: Some(220.into()),
    stop_loss: Some(StopLoss { stop_price: 190.into(), limit_price: None }),
});
```

| `ExitsKind` | Meaning |
|---|---|
| `Bracket` | The first order, followed by its exits |
| `OneCancelsOther` | Two exits; when one fills, the other is cancelled. Needs a limit order |
| `OneTriggersOther` | The first order triggers one exit |

Exits work for stocks and options, in whole numbers, in regular hours, with a limit
or market order. The library checks this before sending anything.

### Choose which shares to sell

Selling a chosen tax lot can change how much tax you owe. Pick up to 8 lots:

```rust
use public_rs::{
    Instrument, PublicClient,
    orders::{OrderKind, OrderRequest, OrderSize, TaxLotChoice},
};

async fn sell_one_lot(client: &PublicClient) -> public_rs::Result<Option<OrderRequest>> {
    let details = client.get_unrealized_tax_lots_for_symbol("AAPL", None).await?;
    let Some(lot) = details.lots.unwrap_or_default().into_iter().next() else {
        return Ok(None);
    };
    let Some(tax_lot_id) = lot.lot_selection_id else {
        return Ok(None);
    };
    let order = OrderRequest::sell(
        Instrument::equity("AAPL"),
        OrderSize::Quantity(lot.quantity),
        OrderKind::Market,
    )
    .tax_lots(vec![TaxLotChoice { tax_lot_id, quantity: lot.quantity }]);
    Ok(Some(order))
}
```

### Sell short

Selling short means selling borrowed shares and hoping to buy them back cheaper.
**If the price rises instead, there is no limit to how much you can lose.**

```rust
use public_rs::{
    PublicClient,
    orders::{OrderKind, OrderRequest},
};

async fn check_short(client: &PublicClient) -> public_rs::Result<()> {
    let order = OrderRequest::short("AAPL", 10.into(), OrderKind::Limit { price: 230.into() });
    let estimate = client.estimate_order(&order).await?;
    if let Some(short) = estimate.short_selling {
        println!("Can the shares be borrowed? {}", short.availability);
    }
    Ok(())
}
```

The estimate shows whether the shares can be borrowed. Send the order with
`place_order`, like any other.

### Trade several options at once

A spread is two options of the same kind and date, one bought and one sold. This
one gains if Apple rises:

```rust
use public_rs::{
    Decimal, PublicClient,
    orders::{MultiLegOrder, SpreadKind},
};

async fn estimate_spread(client: &PublicClient) -> public_rs::Result<()> {
    let order = MultiLegOrder::spread(
        SpreadKind::CallDebit,
        "AAPL270115C00280000",
        "AAPL270115C00270000",
        1,
        Decimal::new(350, 2),
    )?;
    let estimate = client.estimate_multileg_order(&order).await?;
    println!("{:?} costs {:?}", estimate.strategy_name, estimate.estimated_cost);
    Ok(())
}
```

The symbols are the one you sell, then the one you buy. The price is always
positive: the most you'll pay for a debit spread, or the least you'll accept for a
credit spread.

| `SpreadKind` | At the start | Gains if |
|---|---|---|
| `CallDebit` | You pay | The price rises |
| `PutDebit` | You pay | The price falls |
| `CallCredit` | You are paid | The price stays below the option you sell |
| `PutCredit` | You are paid | The price stays above the option you sell |

If you know the strikes but not the symbols, use `spread_from_strikes`:

```rust
use public_rs::{
    Decimal,
    chrono::NaiveDate,
    orders::{MultiLegOrder, SpreadKind},
};

fn build_spread(date: NaiveDate) -> public_rs::Result<MultiLegOrder> {
    let (sell_strike, buy_strike) = (280.into(), 270.into());
    let most_to_pay = Decimal::new(350, 2);
    MultiLegOrder::spread_from_strikes(
        SpreadKind::CallDebit,
        "AAPL",
        date,
        sell_strike,
        buy_strike,
        1,
        most_to_pay,
    )
}
```

For anything else, list 2 to 6 legs yourself. This buys 100 shares and sells a call
on them, then places the **real** order:

```rust
use public_rs::{
    PublicClient,
    orders::{Leg, MultiLegOrder, OpenCloseIndicator, OrderSide},
};

async fn covered_call(client: &PublicClient) -> public_rs::Result<()> {
    let legs = vec![
        Leg::equity("AAPL", OrderSide::Buy, 100),
        Leg::option("AAPL270115C00280000", OrderSide::Sell, OpenCloseIndicator::Open, 1),
    ];
    let order = MultiLegOrder::new(legs, 1, 268.into());
    let placed = client.place_multileg_order(&order).await?;
    println!("Sent order {}", placed.id());
    Ok(())
}
```

With `MultiLegOrder::new`, a negative price means you want to be paid: `-2.50` is
"pay me at least $2.50".

`estimate_multileg_order_what_if` shows the cost without checking your account:

```rust
use public_rs::{PublicClient, orders::MultiLegOrder};

async fn dream_spread(client: &PublicClient, order: &MultiLegOrder) -> public_rs::Result<()> {
    let estimate = client.estimate_multileg_order_what_if(order).await?;
    println!("It would cost {:?}", estimate.estimated_cost);
    Ok(())
}
```

### Follow an order

`place_order` returns a `PlacedOrder`. For an order you already know the ID of, use
`track_order`, which sends nothing by itself.

```rust
use public_rs::PublicClient;

async fn check_order(client: &PublicClient, order_id: &str) -> public_rs::Result<()> {
    let placed = client.track_order(order_id);
    println!("Now: {}", placed.status().await?);
    let order = placed.details().await?;
    println!("Filled {:?} at {:?}", order.filled_quantity, order.average_price);
    Ok(())
}
```

To wait for something, choose what counts as done:

| Function | Waits until |
|---|---|
| `wait_for_fill` | It is completely filled |
| `wait_until_final` | It is over, however it ended |
| `wait_for_status` | It has any status you list |

They check every second. `Wait::up_to(..)` gives up after a while,
`Wait::forever()` never does, and `.every(..)` changes the pace. Giving up doesn't
cancel the order.

```rust
use std::time::Duration;

use public_rs::{Error, Wait, orders::PlacedOrder};

async fn wait_a_minute(placed: &PlacedOrder) -> public_rs::Result<()> {
    let wait = Wait::up_to(Duration::from_secs(60)).every(Duration::from_millis(500));
    match placed.wait_for_fill(wait).await {
        Ok(order) => println!("Filled at {:?}", order.average_price),
        Err(Error::TimedOut { .. }) => println!("Still open"),
        Err(Error::OrderEnded { order }) => {
            println!("Ended as {}: {:?}", order.status, order.reject_reason);
        }
        Err(error) => return Err(error),
    }
    Ok(())
}
```

`watch` reports every change along the way, including partial fills:

```rust
use std::time::Duration;

use public_rs::orders::PlacedOrder;

async fn follow(placed: &PlacedOrder) {
    let mut changes = placed.watch(Duration::from_secs(1));
    while let Some(change) = changes.next().await {
        match change {
            Ok(change) => println!("{:?} -> {}", change.old_status, change.order.status),
            Err(error) => println!("Couldn't check: {error}"),
        }
    }
}
```

### Look up one order

`get_order` finds orders from the last 30 days:

```rust
use public_rs::{Error, PublicClient};

async fn find_order(client: &PublicClient, order_id: &str) -> public_rs::Result<()> {
    match client.get_order(order_id).await {
        Ok(order) => println!("{} is {}", order.instrument.symbol, order.status),
        Err(Error::NotFound(_)) => println!("Not found. If it's new, try again soon"),
        Err(error) => return Err(error),
    }
    Ok(())
}
```

### Search orders

This finds up to 500 orders from the last 30 days:

```rust
use public_rs::{
    Instrument, PublicClient,
    orders::{OrderFilter, OrderStatus},
};

async fn filled_apple_orders(client: &PublicClient) -> public_rs::Result<()> {
    let filter = OrderFilter {
        status: Some(OrderStatus::Filled),
        instruments: vec![Instrument::equity("AAPL")],
        ..OrderFilter::default()
    };
    for order in client.search_orders(&filter).await? {
        println!("{} {:?} at {:?}", order.side, order.filled_quantity, order.average_price);
    }
    Ok(())
}
```

### Cancel an order

`cancel_order` asks Public to cancel. The order may still fill first, so wait to see
how it ended:

```rust
use std::time::Duration;

use public_rs::{PublicClient, Wait};

async fn cancel_and_check(client: &PublicClient, order_id: &str) -> public_rs::Result<()> {
    client.cancel_order(order_id).await?;
    let wait = Wait::up_to(Duration::from_secs(30));
    let order = client.track_order(order_id).wait_until_final(wait).await?;
    println!("It ended as {}", order.status);
    Ok(())
}
```

If you have a `PlacedOrder`, `placed.cancel()` does the same as `cancel_order`.

### Replace an order

This swaps an open order for a new one in a single step. It works for stocks,
options and coin quantities.

```rust
use public_rs::{
    PublicClient,
    orders::{OrderKind, OrderSize, ReplaceRequest},
};

async fn raise_price(client: &PublicClient, order_id: &str) -> public_rs::Result<()> {
    let request = ReplaceRequest::new(order_id, OrderKind::Limit { price: 205.into() })
        .size(OrderSize::Quantity(1.into()));
    let replacement = client.replace_order(&request).await?;
    println!("The new order is {}", replacement.id());
    Ok(())
}
```

- The new order lasts for the trading day unless you set `expiry`.
- You can't replace the first order of a bracket. Its exits accept new prices only,
  so repeat everything else unchanged.
- After `Error::Unconfirmed`, look up the **original** order to see whether it was
  replaced.

### Sell, then sell short

> **Experimental: use with caution.** This sends two real orders. The price can move
> between them, and it can stop halfway. It may change or disappear in any release.

`flatten_and_go_short` sells all your shares of a stock, waits for that to finish,
checks that they are gone, and only then sells short:

```rust
use public_rs::{
    PublicClient,
    experimental::{FlattenAndShort, flatten_and_go_short},
    orders::{OrderKind, OrderRequest},
};

async fn sell_then_short(client: &PublicClient) -> public_rs::Result<()> {
    let short = OrderRequest::short("AAPL", 10.into(), OrderKind::Limit { price: 230.into() });
    let result = flatten_and_go_short(client, &FlattenAndShort::new(short)).await?;
    println!("Sold {}, short order {}", result.initial_quantity, result.short.id());
    Ok(())
}
```

If something fails first, you get `Error::FlattenStopped`, which says at which step.
The sell order isn't cancelled for you and may still be open.

## Watch prices

`watch_prices` asks for prices again and again, and tells you when the last price,
bid or ask changes:

```rust
use std::time::Duration;

use public_rs::{Instrument, PublicClient, quote::PriceEvent};

async fn watch_apple(client: &PublicClient) -> public_rs::Result<()> {
    let wanted = [Instrument::equity("AAPL")];
    let mut prices = client.watch_prices(&wanted, Duration::from_secs(2))?;
    while let Some(event) = prices.next().await {
        match event {
            PriceEvent::Changed(change) => {
                println!("{:?} -> {:?}", change.old.last, change.new.last);
            }
            PriceEvent::Struggling(error) => println!("Having trouble: {error}"),
            PriceEvent::Recovered => println!("Working again"),
            _ => {}
        }
    }
    Ok(())
}
```

- Check every 0.1 to 60 seconds. Public may refuse if you ask too often.
- A price that moves and moves back between two checks is missed.
- The first prices aren't reported, because there is nothing to compare them with.
  Use `get_quotes` for those.
- `Struggling` comes after 10 failed checks in a row, or at once if trying again
  won't help. Checking goes on. Change the 10 with `failures_before_notice`.

### Pause, resume or stop

`control` gives you a handle that works from anywhere, such as another task:

```rust
use std::time::Duration;

use public_rs::{Instrument, PublicClient};

async fn stop_after_a_minute(client: &PublicClient) -> public_rs::Result<()> {
    let wanted = [Instrument::equity("AAPL")];
    let mut prices = client.watch_prices(&wanted, Duration::from_secs(2))?;
    let control = prices.control();
    tokio::spawn(async move {
        tokio::time::sleep(Duration::from_secs(60)).await;
        control.stop();
    });
    while let Some(event) = prices.next().await {
        println!("{event:?}");
    }
    Ok(())
}
```

It also has `pause`, `resume` and `set_interval`. This example needs Tokio's `time`
feature.

## Live order updates

`stream` opens one connection, and Public tells you when your orders and trades
change. It doesn't send prices; use [Watch prices](#watch-prices) for those.

```rust
use public_rs::{
    PublicClient,
    streaming::{LiveUpdate, StreamOptions},
};

async fn follow_orders(client: &PublicClient) -> public_rs::Result<()> {
    let mut updates = client.stream(StreamOptions::default())?;
    while let Some(update) = updates.next().await {
        match update? {
            LiveUpdate::Connected { .. } => {
                let orders = client.get_portfolio().await?.orders;
                println!("Connected with {} open orders", orders.len());
            }
            LiveUpdate::Order { order, .. } => println!("{} is {}", order.order_id, order.status),
            LiveUpdate::Trade { trade, .. } => println!("{} at ${}", trade.quantity, trade.price),
            other => println!("{other:?}"),
        }
    }
    Ok(())
}
```

| `LiveUpdate` | When |
|---|---|
| `Connected` | At the start and after every reconnection |
| `Disconnected` | The connection closed. `reconnect_in` says when it tries again |
| `Order` | An order changed. You get the whole order |
| `Trade` | Something was bought or sold, or a trade was taken back |
| `Unreadable` | Something changed, but the message couldn't be read. Reload your orders |

- **Reload your orders on every `Connected`,** as above. Public never resends what
  you missed.
- Being disconnected is normal. Public closes each connection within 2 hours, and the
  library connects again for you.
- An order and its trade can arrive in either order.
- Public allows 5 open connections per account.

### Change the stream settings

The usual settings follow the client's account. This follows all your accounts, but
only trades, and gives up after 20 failed connections in a row:

```rust
use public_rs::{
    PublicClient,
    streaming::{StreamChannel, StreamOptions},
};

async fn all_trades(client: &PublicClient) -> public_rs::Result<()> {
    let options = StreamOptions {
        channels: vec![StreamChannel::Trade],
        max_reconnects: Some(20),
        ..StreamOptions::all_accounts()
    };
    let mut updates = client.stream(options)?;
    if let Some(update) = updates.next().await {
        println!("{:?}", update?);
    }
    updates.close().await;
    Ok(())
}
```

`close` says goodbye and waits for the connection to end. Dropping `updates` also
closes it, without waiting.

## Errors

Every call to Public returns a `public_rs::Result`. Temporary failures have already
been retried by the time you see them.

```rust
use public_rs::{Error, Instrument, PublicClient};

async fn careful(client: &PublicClient) {
    match client.get_quotes(&[Instrument::equity("AAPL")]).await {
        Ok(quotes) => println!("{} prices", quotes.len()),
        Err(Error::Unauthorized(_)) => println!("Check your secret key"),
        Err(Error::RateLimited { retry_after, .. }) => println!("Too fast. Wait {retry_after:?}"),
        Err(Error::Network(problem)) => println!("Couldn't reach Public: {problem}"),
        Err(error) => println!("Something else: {error}"),
    }
}
```

| Error | What happened | What to do |
|---|---|---|
| `InvalidInput` | A setting or value was refused before sending | Fix the value it names |
| `Unauthorized` | Public rejected your key | Check the key |
| `BadRequest` | Public rejected the request | Read its message |
| `NotFound` | It doesn't exist | Check the ID; a new order can take a few seconds |
| `RateLimited` | Too many requests | Wait for `retry_after`, then ask less often |
| `Server` | Public had a problem | Try again later |
| `Api` | Any other refusal | Read its message |
| `Network` | Public couldn't be reached | Check your connection |
| `Decode` | The answer had an unexpected shape | Update the library or report it |
| `Unconfirmed` | **The order may exist** | [Look it up first](#if-the-connection-drops) |
| `TimedOut` | You waited as long as you allowed | The order may still be open; check it |
| `OrderEnded` | The order ended without what you waited for | Look at `order.status` |
| `Disconnected` | Live updates gave up | Call `stream` again |
| `FlattenStopped` | The sell-then-short stopped partway | Check the sell order |
| `StillHolding` | Shares were left after selling; found inside `FlattenStopped` | Check your holdings |

Errors that come from Public carry an `ApiError` with the `status`, the `message`
and sometimes Public's own `code`.

## Good to know

- **Prices are exact decimals.** A price Public doesn't have is `None`, not zero.
- **Numbers are never rounded.** `0.1234` is sent as `0.1234`.
- **New words don't break anything.** An account type or order status this library
  doesn't know is kept as `Other("THE_WORD")`.
- **Every order has its own ID,** chosen when you build it. Save `order.id()` before
  sending, so you can find the order if your program stops.
- **There is no blocking version.** Every call that contacts Public is async.

## Development

```text
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
```

Tests use a fake server on your computer and never contact Public. `cargo test` also
checks that the Rust examples on this page compile. The `publicdotcom-py` folder is
Public's own Python SDK, kept only as a reference.

`tests/it/parity.rs` checks that this library sends what the Python SDK sends. After
updating the Python folder, run `parity/record.py` (instructions are at its top).
It saves new recordings, and fails if Python gained a function that
`parity/functions.toml` doesn't mention.

GitHub runs all of these checks on every push to `master` and every pull request.

### Release a new version

1. Raise `version` in `Cargo.toml` and run `cargo check` to update `Cargo.lock`.
2. Describe the version at the top of [CHANGELOG.md](CHANGELOG.md), under a heading
   with its date, such as `## 0.2.0 — 2027-01-31`.
3. Push all three to `master`.
4. On GitHub, open **Actions**, choose **Release** and press **Run workflow**.

It runs every check again, publishes to crates.io, then creates the tag and the
GitHub release, with your notes from the changelog. It stops if that version already
has a tag, or if its notes or date are missing. You can't change a
version once it's published, only release a newer one.

The first version must be published by hand. Replace "Unreleased" with the date in
the changelog, commit and push, then run:

```text
cargo publish
.github/release-notes.sh 0.1.0 | gh release create v0.1.0 --title v0.1.0 --notes-file - --target master
```

After that, add this repository under the crate's **Settings → Trusted Publishing** on crates.io,
with workflow `release.yml` and environment `crates-io`.

## License

[Apache License 2.0](./LICENSE).

This library was written by following Public's Python SDK,
[publicdotcom-py](https://github.com/PublicDotCom/publicdotcom-py), Copyright 2025
public.com, Apache License 2.0.
