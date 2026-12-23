#![doc = include_str!("../README.md")]
#![forbid(unsafe_code)]

mod api;
mod auth;
mod client;
mod config;
mod error;
mod http;
pub mod models;

pub use client::{PublicClient, PublicClientBuilder};
pub use error::{ApiError, Error, Result};
pub use models::Instrument;
pub use rust_decimal::Decimal;
