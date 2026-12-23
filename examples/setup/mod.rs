use std::{env, error::Error};

use public_rs::{Decimal, PublicClient};

/// Signs in with the settings in `.env`, using the first account unless
/// `PUBLIC_ACCOUNT_ID` names another.
pub async fn client() -> Result<PublicClient, Box<dyn Error>> {
    dotenvy::dotenv().ok();
    let secret = setting("PUBLIC_API_SECRET_KEY")
        .ok_or("Copy .env.example to .env and fill in PUBLIC_API_SECRET_KEY.")?;
    let client = PublicClient::builder(secret).build()?;
    let account_id = match setting("PUBLIC_ACCOUNT_ID") {
        Some(account_id) => account_id,
        None => {
            let accounts = client.get_accounts().await?;
            let first = accounts.into_iter().next();
            first.ok_or("This key has no accounts.")?.account_id
        }
    };
    Ok(client.with_account(account_id))
}

fn setting(name: &str) -> Option<String> {
    env::var(name).ok().filter(|value| !value.trim().is_empty())
}

#[allow(dead_code, reason = "not every example shows money")]
pub fn dollars(amount: Option<Decimal>) -> String {
    amount.map_or_else(|| "unknown".to_owned(), |amount| format!("${amount}"))
}
