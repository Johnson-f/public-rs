//! Accounts, holdings, past activity and tax lots.

mod models;

pub use models::*;

use rust_decimal::Decimal;
use serde::Deserialize;

use crate::{
    client::PublicClient,
    common::{required, time_text},
    error::Result,
    http::Query,
};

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

    /// Gets one page of past trades, deposits, dividends and other events.
    pub async fn get_history(&self, filter: &HistoryFilter) -> Result<HistoryPage> {
        let query = Query::default()
            .one("start", filter.start.map(time_text))
            .one("end", filter.end.map(time_text))
            .one("pageSize", filter.page_size)
            .one("nextToken", filter.next_token.as_ref());
        self.get_with(
            &["userapigateway", "trading", self.account()?, "history"],
            query,
        )
        .await
    }

    /// Gets the gains and losses on everything you still hold.
    pub async fn get_unrealized_tax_lots(&self) -> Result<TaxLotSummary> {
        let account = self.account()?;
        self.get(&[
            "userapigateway",
            "trading",
            account,
            "taxlots",
            "unrealized",
        ])
        .await
    }

    /// Gets each lot of one symbol. Pass a price to see the gain at that price.
    pub async fn get_unrealized_tax_lots_for_symbol(
        &self,
        symbol: &str,
        price: Option<Decimal>,
    ) -> Result<TaxLotDetails> {
        let path = [
            "userapigateway",
            "trading",
            self.account()?,
            "taxlots",
            "unrealized",
            required("symbol", symbol)?,
        ];
        self.get_with(&path, Query::default().one("price", price))
            .await
    }

    /// Gets all open tax lots as a CSV file.
    pub async fn get_unrealized_tax_lots_csv(&self) -> Result<TaxLotFile> {
        let account = self.account()?;
        self.get(&[
            "userapigateway",
            "trading",
            account,
            "taxlots",
            "csv",
            "unrealized",
        ])
        .await
    }
}
