//! Shows your accounts, one account's holdings, and the price of Apple.

use std::env;
use std::error::Error;

use public_rs::{Decimal, Instrument, PublicClient};

#[tokio::main]
async fn main() -> Result<(), Box<dyn Error>> {
    dotenvy::dotenv().ok();
    let Some(secret) = setting("PUBLIC_API_SECRET_KEY") else {
        return Err("Copy .env.example to .env and fill in PUBLIC_API_SECRET_KEY.".into());
    };

    let client = PublicClient::builder(secret).build()?;
    let accounts = client.get_accounts().await?;
    println!("Accounts:");
    for account in &accounts {
        println!(
            "  {}  {}",
            last_four(&account.account_id),
            account.account_type
        );
    }

    let account_id = setting("PUBLIC_ACCOUNT_ID")
        .or_else(|| accounts.first().map(|account| account.account_id.clone()))
        .ok_or("This key has no accounts.")?;
    let client = client.with_account(&account_id);

    let portfolio = client.get_portfolio().await?;
    println!("\nHoldings in {}:", last_four(&account_id));
    for position in &portfolio.positions {
        println!(
            "  {:<24} {:>14}  worth {}",
            position.instrument.symbol,
            position.quantity,
            dollars(position.current_value)
        );
    }
    println!("  Total: {}", dollars(portfolio.total_account_value));
    println!("  Open orders: {}", portfolio.orders.len());

    for quote in client.get_quotes(&[Instrument::equity("AAPL")]).await? {
        println!(
            "\n{}: last {}, bid {}, ask {}",
            quote.instrument.symbol,
            dollars(quote.last),
            dollars(quote.bid),
            dollars(quote.ask)
        );
    }
    Ok(())
}

fn setting(name: &str) -> Option<String> {
    env::var(name).ok().filter(|value| !value.trim().is_empty())
}

fn last_four(account_id: &str) -> String {
    let skip = account_id.chars().count().saturating_sub(4);
    format!("...{}", account_id.chars().skip(skip).collect::<String>())
}

fn dollars(amount: Option<Decimal>) -> String {
    amount.map_or_else(|| "unknown".to_owned(), |amount| format!("${amount}"))
}
