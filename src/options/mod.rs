//! Options: expiration dates, prices, Greeks and symbols.

mod models;
mod symbol;

pub use models::*;
pub use symbol::OptionSymbol;

use chrono::NaiveDate;
use serde::Deserialize;
use sonic_rs::json;

use crate::{
    client::PublicClient,
    common::{Instrument, invalid, required},
    error::{Error, Result},
    http::Query,
    orders::Leg,
};

const MOST_GREEKS: usize = 250;

#[derive(Deserialize)]
struct GreeksResponse {
    greeks: Vec<OptionGreeks>,
}

impl PublicClient {
    /// Lists the dates an instrument's options expire.
    pub async fn get_option_expirations(
        &self,
        instrument: &Instrument,
    ) -> Result<OptionExpirations> {
        let account = self.account()?;
        self.post_lookup(
            &[
                "userapigateway",
                "marketdata",
                account,
                "option-expirations",
            ],
            json!({ "instrument": instrument }),
        )
        .await
    }

    /// Gets every option for one expiration date.
    pub async fn get_option_chain(
        &self,
        instrument: &Instrument,
        expiration: NaiveDate,
    ) -> Result<OptionChain> {
        let account = self.account()?;
        self.post_lookup(
            &["userapigateway", "marketdata", account, "option-chain"],
            json!({ "instrument": instrument, "expirationDate": expiration }),
        )
        .await
    }

    /// Gets how 1 to 250 options are expected to react to changes.
    pub async fn get_option_greeks(&self, symbols: &[&str]) -> Result<Vec<OptionGreeks>> {
        let account = self.account()?;
        if symbols.is_empty() || symbols.len() > MOST_GREEKS {
            return invalid(format!("ask for 1 to {MOST_GREEKS} options"));
        }
        let response: GreeksResponse = self
            .get_with(
                &["userapigateway", "option-details", account, "greeks"],
                Query::default().many("osiSymbols", symbols),
            )
            .await?;
        Ok(response.greeks)
    }

    /// Like [`get_option_greeks`](Self::get_option_greeks), for one option.
    pub async fn get_option_greek(&self, symbol: &str) -> Result<OptionGreeks> {
        let greeks = self.get_option_greeks(&[symbol]).await?;
        greeks
            .into_iter()
            .next()
            .ok_or_else(|| Error::Decode(format!("the answer had nothing for {symbol}")))
    }

    /// Gets the combined price of several options, with an optional stock part.
    pub async fn get_strategy_quote(
        &self,
        base_symbol: &str,
        option_legs: &[Leg],
        equity_leg: Option<&Leg>,
    ) -> Result<StrategyQuote> {
        let account = self.account()?;
        let mut body = json!({
            "baseSymbol": required("base symbol", base_symbol)?,
            "optionLegs": option_legs.iter().map(Leg::quote_json).collect::<Vec<_>>(),
        });
        if let Some(leg) = equity_leg {
            body["equityLeg"] = leg.quote_json();
        }
        let path = [
            "userapigateway",
            "option-details",
            account,
            "strategy-details",
            "quote",
        ];
        self.post_lookup(&path, body).await
    }
}
