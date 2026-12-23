//! **Experimental: use with caution.** These shortcuts send several real orders
//! one after another. Prices can move between them, and it can stop halfway.
//! They may change or disappear in any release.

use std::time::Duration;

use uuid::Uuid;

use crate::{
    Decimal,
    client::PublicClient,
    common::{Instrument, InstrumentType, Wait},
    error::{Error, FlattenStep, Result},
    orders::{
        OpenCloseIndicator, Order, OrderKind, OrderRequest, OrderSide, OrderSize, PlacedOrder,
    },
};

const USUAL_WAIT: Duration = Duration::from_secs(60);

/// What [`flatten_and_go_short`] should do.
///
/// Both order IDs are chosen when this is built. If the result is unclear,
/// running the same value again can't sell or short twice.
#[derive(Debug, Clone, PartialEq)]
#[must_use]
pub struct FlattenAndShort {
    short: OrderRequest,
    sell_order_id: Uuid,
    wait: Wait,
}

impl FlattenAndShort {
    /// `short` is the order to end with, from [`OrderRequest::short`].
    pub fn new(short: OrderRequest) -> Self {
        Self {
            short,
            sell_order_id: Uuid::new_v4(),
            wait: Wait::up_to(USUAL_WAIT),
        }
    }

    pub fn sell_order_id(&self) -> Uuid {
        self.sell_order_id
    }

    pub fn with_sell_order_id(mut self, id: Uuid) -> Self {
        self.sell_order_id = id;
        self
    }

    /// How long to wait for the sale. Default: 60 seconds.
    pub fn wait(mut self, wait: Wait) -> Self {
        self.wait = wait;
        self
    }

    fn check(&self) -> Result<()> {
        let short = &self.short;
        if short.side != OrderSide::Sell
            || short.open_close != Some(OpenCloseIndicator::Open)
            || short.instrument.instrument_type != InstrumentType::Equity
        {
            return Err(Error::InvalidInput(
                "build the short order with OrderRequest::short".to_owned(),
            ));
        }
        short.check()
    }

    fn sell_request(&self, quantity: Decimal) -> OrderRequest {
        let sell = OrderRequest::sell(
            Instrument::equity(self.short.instrument.symbol.clone()),
            OrderSize::Quantity(quantity),
            OrderKind::Market,
        )
        .open_close(OpenCloseIndicator::Close)
        .with_id(self.sell_order_id);
        match &self.short.session {
            Some(session) => sell.session(session.clone()),
            None => sell,
        }
    }
}

/// What [`flatten_and_go_short`] did.
#[derive(Debug, Clone)]
#[non_exhaustive]
pub struct FlattenedAndShorted {
    /// How many shares you held at the start.
    pub initial_quantity: Decimal,
    /// The filled sell order, if there was anything to sell.
    pub sell: Option<Order>,
    /// The short order. It was sent, but may not have filled.
    pub short: PlacedOrder,
}

/// **Experimental: use with caution.** Sells all your shares of a stock at the
/// market price, waits for that to finish, then sells it short.
///
/// These are two separate real orders, and the price can move between them.
/// After selling short, there is no limit to how much you can lose.
///
/// If anything goes wrong first, no short order is sent, and
/// [`Error::FlattenStopped`] says which step failed. The sell order is **not**
/// cancelled for you and may still be open. If you stop waiting for this
/// function halfway, look up both order IDs.
pub async fn flatten_and_go_short(
    client: &PublicClient,
    request: &FlattenAndShort,
) -> Result<FlattenedAndShorted> {
    request.check()?;
    let stopped = |step, sell_order_id: Option<&str>| {
        let sell_order_id = sell_order_id.map(str::to_owned);
        move |source| Error::FlattenStopped {
            step,
            sell_order_id,
            source: Box::new(source),
        }
    };
    let symbol = &request.short.instrument.symbol;
    let initial_quantity = held(client, symbol)
        .await
        .map_err(stopped(FlattenStep::ReadingHolding, None))?;

    let mut sell = None;
    if initial_quantity > Decimal::ZERO {
        let placed = client
            .place_order(&request.sell_request(initial_quantity))
            .await
            .map_err(|error| {
                let id = match &error {
                    Error::Unconfirmed { id, .. } => Some(id.clone()),
                    _ => None,
                };
                stopped(FlattenStep::PlacingSell, id.as_deref())(error)
            })?;
        let filled = placed
            .wait_for_fill(request.wait)
            .await
            .map_err(stopped(FlattenStep::WaitingForSell, Some(placed.id())))?;
        let checking = stopped(FlattenStep::CheckingHolding, Some(placed.id()));
        match held(client, symbol).await {
            Ok(quantity) if quantity > Decimal::ZERO => {
                return Err(checking(Error::StillHolding { quantity }));
            }
            Ok(_) => {}
            Err(error) => return Err(checking(error)),
        }
        sell = Some(filled);
    }

    let sell_id = sell.as_ref().map(|order| order.order_id.as_str());
    let short = client
        .place_order(&request.short)
        .await
        .map_err(stopped(FlattenStep::PlacingShort, sell_id))?;
    Ok(FlattenedAndShorted {
        initial_quantity,
        sell,
        short,
    })
}

async fn held(client: &PublicClient, symbol: &str) -> Result<Decimal> {
    let positions = client.get_portfolio().await?.positions;
    Ok(positions
        .iter()
        .filter(|position| {
            position.instrument.instrument_type == InstrumentType::Equity
                && position
                    .instrument
                    .symbol
                    .trim()
                    .eq_ignore_ascii_case(symbol)
        })
        .map(|position| position.quantity)
        .sum())
}
