use serde::Deserialize;

use crate::client::PublicClient;
use crate::error::Result;
use crate::models::{Account, Portfolio};

#[derive(Deserialize)]
struct AccountsResponse {
    accounts: Vec<Account>,
}

impl PublicClient {
    /// Lists your accounts. Works without an account number.
    pub async fn get_accounts(&self) -> Result<Vec<Account>> {
        let response: AccountsResponse =
            self.get(&["userapigateway", "trading", "account"]).await?;
        Ok(response.accounts)
    }

    /// Gets the account's holdings, buying power and open orders.
    pub async fn get_portfolio(&self) -> Result<Portfolio> {
        let account = self.account()?;
        self.get(&["userapigateway", "trading", account, "portfolio", "v2"])
            .await
    }
}
