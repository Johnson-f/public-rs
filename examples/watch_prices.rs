//! Prints Apple and Bitcoin prices as they change. Press Ctrl+C to stop.

mod setup;

use std::{error::Error, time::Duration};

use public_rs::{Instrument, quote::PriceEvent};
use setup::dollars;

#[tokio::main]
async fn main() -> Result<(), Box<dyn Error>> {
    let client = setup::client().await?;
    let instruments = [Instrument::equity("AAPL"), Instrument::crypto("BTC")];
    let mut prices = client.watch_prices(&instruments, Duration::from_secs(2))?;
    println!("Watching. Stocks only move while the market is open.");
    while let Some(event) = prices.next().await {
        match event {
            PriceEvent::Changed(change) => println!(
                "{}: last {}, bid {}, ask {}",
                change.new.instrument.symbol,
                dollars(change.new.last),
                dollars(change.new.bid),
                dollars(change.new.ask)
            ),
            PriceEvent::Struggling(error) => println!("Having trouble: {error}"),
            other => println!("{other:?}"),
        }
    }
    Ok(())
}
