use std::time::Duration;

use rust_decimal::Decimal;

use crate::orders::Order;

/// The result of every fallible function in this crate.
pub type Result<T> = std::result::Result<T, Error>;

/// Everything that can go wrong.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum Error {
    /// A setting or argument was refused before anything was sent.
    #[error("invalid input: {0}")]
    InvalidInput(String),
    /// The secret key or access token was rejected (HTTP 401).
    #[error("not signed in: {0}")]
    Unauthorized(ApiError),
    /// Public rejected the request (HTTP 400).
    #[error("bad request: {0}")]
    BadRequest(ApiError),
    /// The requested thing doesn't exist (HTTP 404).
    #[error("not found: {0}")]
    NotFound(ApiError),
    /// Too many requests (HTTP 429), even after retrying.
    #[error("too many requests: {error}")]
    RateLimited {
        error: ApiError,
        /// How long Public asked us to wait, if it said.
        retry_after: Option<Duration>,
    },
    /// Public had a problem (HTTP 5xx), even after retrying.
    #[error("server error: {0}")]
    Server(ApiError),
    /// Any other unsuccessful HTTP status.
    #[error("unexpected response: {0}")]
    Api(ApiError),
    /// Public couldn't be reached, even after retrying.
    #[error("network error: {0}")]
    Network(#[source] Box<dyn std::error::Error + Send + Sync>),
    /// The answer didn't have the expected shape.
    #[error("couldn't read the answer: {0}")]
    Decode(String),
    /// The connection failed at a point where Public may have acted anyway.
    /// **The order may exist.** Look it up by `id` before trying anything else.
    ///
    /// "Not found" straight away isn't proof: a new order can take a few
    /// seconds to appear. Sending the same request value again is safe, because
    /// it carries the same ID. Building a new one is not.
    #[error("unconfirmed: request {id} may have gone through ({source})")]
    Unconfirmed {
        /// The order ID. For a replacement, the ID of the replacement request;
        /// look up the original order to see whether it was replaced.
        id: String,
        source: Box<Error>,
    },
    /// Waiting took longer than allowed. What you waited for may still happen.
    #[error("gave up waiting")]
    TimedOut {
        /// The order as last seen, when waiting for one.
        last_order: Option<Box<Order>>,
    },
    /// The order ended without reaching what you waited for.
    #[error("the order ended as {}", order.status)]
    OrderEnded { order: Box<Order> },
    /// Live updates stopped after too many failed connections.
    #[error("live updates stopped: {0}")]
    Disconnected(String),
    /// Some shares were still held after selling them all.
    #[error("still holding {quantity} after selling")]
    StillHolding { quantity: Decimal },
    /// The experimental sell-then-short stopped partway.
    #[error("stopped while {step}, sell order {}: {source}", sell_order_id.as_deref().unwrap_or("not sent"))]
    FlattenStopped {
        step: FlattenStep,
        /// The sell order, if it was or may have been sent. It is **not**
        /// cancelled for you and may still be open.
        sell_order_id: Option<String>,
        source: Box<Error>,
    },
}

/// Where [`flatten_and_go_short`](crate::experimental::flatten_and_go_short) stopped.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum FlattenStep {
    ReadingHolding,
    PlacingSell,
    WaitingForSell,
    CheckingHolding,
    PlacingShort,
}

impl std::fmt::Display for FlattenStep {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::ReadingHolding => "reading the holding",
            Self::PlacingSell => "placing the sell order",
            Self::WaitingForSell => "waiting for the sell order",
            Self::CheckingHolding => "checking the holding was sold",
            Self::PlacingShort => "placing the short order",
        })
    }
}

/// What Public said when it refused a request.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("HTTP {status}: {message}")]
#[non_exhaustive]
pub struct ApiError {
    pub status: u16,
    pub message: String,
    /// Public's own error code, when it sends one.
    pub code: Option<String>,
}
