# Public-rs
Unofficial SDK for the Public brokerage API

This Rust library reads your accounts, holdings and current prices from
[Public.com](https://public.com/api/docs). It is not made or supported by
Public. **It can't place, change or cancel orders yet.**

## Try it

1. Create a secret key in Public's API settings.
2. Copy `.env.example` to `.env` and paste the key after `PUBLIC_API_SECRET_KEY=`.
   Git ignores `.env`, so the key stays on your computer.
3. Run `cargo run --example look_around`.

It lists your accounts, then shows the first one's holdings and the price of
Apple. To pick another account, fill in `PUBLIC_ACCOUNT_ID`.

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

## Good to know

- **Sign-in is automatic.** The library swaps your key for a temporary access
  token and reuses it. Clones and `with_account` share it.
- **Temporary failures are retried** up to 3 times.
- **Prices are exact decimals.** A price Public doesn't have is `None`, not zero.
- **New words don't break anything.** An account type or order status this
  library doesn't know is kept as `Other("THE_WORD")`.
- **Retirement (IRA) accounts:** Public's Python SDK says portfolios work only
  for non-IRA accounts.

## Development

```text
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
```

Tests use a fake server on your computer and never contact Public. The
`publicdotcom-py` folder is Public's own Python SDK, kept only as a reference.
