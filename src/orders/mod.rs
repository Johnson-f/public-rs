//! Building orders and following them.
//!
//! Nothing is sent while building an order. [`PublicClient::estimate_order`]
//! shows what it would cost, and [`PublicClient::place_order`] sends it.
//!
//! [`PublicClient::estimate_order`]: crate::PublicClient::estimate_order
//! [`PublicClient::place_order`]: crate::PublicClient::place_order

mod amounts;
mod estimate;
mod models;
mod multi_leg;
mod place;
mod placed;
mod replace;
mod request;
mod shortcuts;
mod spreads;

pub use models::*;
pub use multi_leg::{Leg, MultiLegOrder};
pub use placed::{OrderUpdate, OrderWatch, PlacedOrder};
pub use replace::ReplaceRequest;
pub use request::{
    Exits, ExitsKind, Expiry, OrderKind, OrderRequest, OrderSize, StopLoss, TaxLotChoice,
};
pub use spreads::SpreadKind;
