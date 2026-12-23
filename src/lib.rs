#![doc = include_str!("../README.md")]
#![forbid(unsafe_code)]

pub mod account;
pub mod bonds;
pub mod chart;
mod client;
mod common;
mod error;
pub mod events;
pub mod experimental;
mod http;
pub mod instruments;
pub mod options;
pub mod orders;
pub mod quote;
pub mod streaming;

pub use chrono;
pub use client::{PublicClient, PublicClientBuilder};
pub use common::{Instrument, InstrumentType, Wait};
pub use error::{ApiError, Error, FlattenStep, Result};
pub use rust_decimal::Decimal;
pub use uuid::Uuid;
