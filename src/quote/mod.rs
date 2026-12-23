//! Current prices, and watching them change.

mod models;
mod watch;

pub use models::*;
pub use watch::*;

use serde::Deserialize;
use sonic_rs::json;

use crate::{
    client::PublicClient,
    common::Instrument,
    error::{Error, Result},
};

#[derive(Deserialize)]
struct QuotesResponse {
    quotes: Vec<Quote>,
}

impl PublicClient {
    /// Gets current prices.
    pub async fn get_quotes(&self, instruments: &[Instrument]) -> Result<Vec<Quote>> {
        let account = self.account()?;
        if instruments.is_empty() {
            return Err(Error::InvalidInput(
                "ask for at least one instrument".to_owned(),
            ));
        }
        let response: QuotesResponse = self
            .post_lookup(
                &["userapigateway", "marketdata", account, "quotes"],
                json!({ "instruments": instruments }),
            )
            .await?;
        Ok(response.quotes)
    }
}
