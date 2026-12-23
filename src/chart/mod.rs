//! Price charts.

mod models;

pub use models::*;

use crate::{
    client::PublicClient,
    common::{InstrumentType, invalid, required},
    error::Result,
    events::EventChartPeriod,
    http::Query,
};

const MOST_CONTRACTS: usize = 8;

impl PublicClient {
    /// Gets a price chart.
    pub async fn get_bars(&self, request: &BarsRequest) -> Result<Bars> {
        let kind = &request.instrument.instrument_type;
        if !matches!(
            kind,
            InstrumentType::Equity
                | InstrumentType::Crypto
                | InstrumentType::Option
                | InstrumentType::Index
                | InstrumentType::EventContract
        ) {
            return invalid(format!("there are no price charts for {kind}"));
        }
        if request.period == BarPeriod::SincePurchase && request.purchase_date.is_none() {
            return invalid("a chart since purchase needs purchase_date");
        }
        let mut path = vec![
            "userapigateway",
            "historicdata",
            kind.as_str(),
            required("symbol", &request.instrument.symbol)?,
            request.period.as_str(),
        ];
        path.extend(request.bar_size.as_ref().map(|size| size.as_str()));
        let query = Query::default()
            .one("purchaseDate", request.purchase_date)
            .one("tradingSessionToggle", request.sessions.as_ref())
            .one("ipoDate", request.ipo_date);
        self.get_with(&path, query).await
    }

    /// Gets charts for 1 to 8 contracts of one event. A contract without data
    /// is left out of the answer, and charts can start at different times.
    pub async fn get_event_contract_bars(
        &self,
        event_id: &str,
        period: &EventChartPeriod,
        contract_symbols: &[&str],
    ) -> Result<EventCharts> {
        let symbols: Vec<_> = contract_symbols
            .iter()
            .map(|symbol| symbol.trim())
            .filter(|symbol| !symbol.is_empty())
            .collect();
        if symbols.is_empty() || symbols.len() > MOST_CONTRACTS {
            return invalid(format!("ask for 1 to {MOST_CONTRACTS} contracts"));
        }
        let path = [
            "userapigateway",
            "historicdata",
            "event-contracts",
            required("event ID", event_id)?,
            "bars",
            period.as_str(),
        ];
        let query = Query::default().one("symbols", Some(symbols.join(",")));
        self.get_with(&path, query).await
    }
}
