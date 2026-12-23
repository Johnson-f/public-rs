//! What can be traded, and how.

mod models;

pub use models::*;

use serde::Deserialize;

use crate::{
    client::PublicClient,
    common::{Instrument, required},
    error::Result,
    http::Query,
};

#[derive(Deserialize)]
struct InstrumentsResponse {
    instruments: Vec<InstrumentInfo>,
}

impl PublicClient {
    /// Lists what can be traded.
    pub async fn get_all_instruments(
        &self,
        filter: &InstrumentFilter,
    ) -> Result<Vec<InstrumentInfo>> {
        let query = Query::default()
            .many("typeFilter", &filter.types)
            .many("tradingFilter", &filter.trading)
            .many("fractionalTradingFilter", &filter.fractional_trading)
            .many("optionTradingFilter", &filter.option_trading)
            .many("optionSpreadTradingFilter", &filter.option_spread_trading);
        let path = ["userapigateway", "trading", "instruments"];
        let response: InstrumentsResponse = self.get_with(&path, query).await?;
        Ok(response.instruments)
    }

    /// Looks up what you can do with one instrument.
    pub async fn get_instrument(&self, instrument: &Instrument) -> Result<InstrumentInfo> {
        self.get(&[
            "userapigateway",
            "trading",
            "instruments",
            required("symbol", &instrument.symbol)?,
            instrument.instrument_type.as_str(),
        ])
        .await
    }
}
