# Public-rs
Unofficial SDK for the Public brokerage API

This Rust library does everything Public's own Python SDK does with a secret
key: it reads your accounts, prices, charts, options, bonds and prediction
markets, places and follows orders, and gets live updates. It is not made or
supported by [Public.com](https://public.com/api/docs).

> **Placing orders spends real money, and has only been tested against a fake
> server so far.** Reading accounts, holdings and prices has been tried with a
> real account. Start with a very small order that you check in the Public app.

## Try it

1. Create a secret key in Public's API settings.
2. Copy `.env.example` to `.env` and paste the key after `PUBLIC_API_SECRET_KEY=`.
   Git ignores `.env`, so the key stays on your computer.
3. Run `cargo run --example look_around`.

It lists your accounts, then shows the first one's holdings and the price of
Apple. To pick another account, fill in `PUBLIC_ACCOUNT_ID`.

| Example | What it does | Uses real money? |
|---|---|---|
| `look_around` | Lists accounts, holdings and a price | No |
| `estimate_order` | Shows what one Apple share would cost | No |
| `watch_prices` | Prints prices as they change | No |
| `live_updates` | Prints your order changes as they happen | No |
| `place_order` | Shows the cost, asks you, then buys | **Yes** |

## Use it

```rust,no_run
use public_rs::{Instrument, PublicClient};

# async fn run() -> public_rs::Result<()> {
let client = PublicClient::new("your secret key", "your account number")?;

let portfolio = client.get_portfolio().await?;
println!("You hold {} things", portfolio.positions.len());

for quote in client.get_quotes(&[Instrument::equity("AAPL")]).await? {
    println!("{}: {:?}", quote.instrument.symbol, quote.last);
}
# Ok(())
# }
```

If you don't know your account number yet, leave it out:

```rust,no_run
# async fn run() -> public_rs::Result<()> {
let client = public_rs::PublicClient::builder("your secret key").build()?;
for account in client.get_accounts().await? {
    println!("{} is a {} account", account.account_id, account.account_type);
}
# Ok(())
# }
```

### Place an order

Nothing is sent while you build an order. You can see the cost first.

```rust,no_run
use std::time::Duration;
use public_rs::{
    Error, Instrument, PublicClient, Wait,
    orders::{OrderKind, OrderRequest, OrderSize},
};

# async fn run(client: PublicClient) -> public_rs::Result<()> {
let order = OrderRequest::buy(
    Instrument::equity("AAPL"),
    OrderSize::Quantity(1.into()),
    OrderKind::Limit { price: 200.into() },
);
println!("Would cost {:?}", client.estimate_order(&order).await?.estimated_cost);

match client.place_order(&order).await {
    Ok(placed) => {
        let filled = placed.wait_for_fill(Wait::up_to(Duration::from_secs(60))).await?;
        println!("Bought at {:?}", filled.average_price);
    }
    Err(Error::Unconfirmed { id, .. }) => println!("Order {id} may exist. Look it up!"),
    Err(error) => println!("No order was placed: {error}"),
}
# Ok(())
# }
```

**If the connection drops while you place an order,** nobody can tell right away
whether Public got it. You then get `Error::Unconfirmed` with the order's ID.

- Look it up with `get_order`. A new order can be "not found" for a few seconds,
  so check again before deciding it doesn't exist.
- Sending the **same** `order` value again is meant to be safe: it carries the
  same ID, and Public says it ignores repeats.
- Don't build a **new** order until you know. That one could buy twice.

A timeout while waiting for a fill doesn't cancel anything. Call `cancel`, then
`wait_until_final` to see how it ended, because it may still fill first.

### Follow prices and orders

`watch_prices` asks for prices again and again and tells you what changed.
`stream` has Public tell you when an order or trade changes. Both are loops:

```rust,no_run
use public_rs::streaming::{LiveUpdate, StreamOptions};

# async fn run(client: public_rs::PublicClient) -> public_rs::Result<()> {
let mut updates = client.stream(StreamOptions::default())?;
while let Some(update) = updates.next().await {
    match update? {
        // Public never resends what you missed, so reload here.
        LiveUpdate::Connected { .. } => println!("{:?}", client.get_portfolio().await?.orders),
        LiveUpdate::Order { order, .. } => println!("{} is {}", order.order_id, order.status),
        _ => {}
    }
}
# Ok(())
# }
```

## Good to know

- **Sign-in is automatic.** The library swaps your key for a temporary access
  token and reuses it. Clones and `with_account` share it.
- **Temporary failures are retried** up to 3 times.
- **Prices are exact decimals.** A price Public doesn't have is `None`, not zero.
- **New words don't break anything.** An account type or order status this
  library doesn't know is kept as `Other("THE_WORD")`.
- **Retirement (IRA) accounts:** Public's Python SDK says portfolios work only
  for non-IRA accounts.
- **Numbers are never rounded.** `0.1234` is sent as `0.1234`.
- **The `experimental` module** has a shortcut that sells a stock and then bets
  against it. It sends two real orders and can stop halfway. Read its warnings.
- **Coming from Python?** `PARITY.md` lists what works differently here.

## Development

```text
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
```

Tests use a fake server on your computer and never contact Public. The
`publicdotcom-py` folder is Public's own Python SDK, kept only as a reference.

`tests/it/parity.rs` checks that this library sends what the Python SDK sends. After
updating the Python folder, run `parity/record.py` (instructions are at its top).
It saves new recordings, and fails if Python gained a function that
`parity/functions.toml` doesn't mention.
