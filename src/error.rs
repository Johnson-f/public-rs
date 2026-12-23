use std::time::Duration;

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
