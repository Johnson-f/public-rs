//! Prints order and trade updates as they happen. Press Ctrl+C to stop.

mod setup;

use std::error::Error;

use public_rs::streaming::{LiveUpdate, StreamOptions};

#[tokio::main]
async fn main() -> Result<(), Box<dyn Error>> {
    let client = setup::client().await?;
    let mut updates = client.stream(StreamOptions::default())?;
    while let Some(update) = updates.next().await {
        match update? {
            LiveUpdate::Connected { .. } => println!("Connected. Waiting for order changes."),
            LiveUpdate::Disconnected { reason, .. } => println!("Disconnected: {reason}"),
            LiveUpdate::Order { order, .. } => println!(
                "Order: {} {} is {}",
                order.side, order.instrument.symbol, order.status
            ),
            LiveUpdate::Trade { trade, .. } => println!(
                "Trade: {} {} {} at ${}",
                trade.side, trade.quantity, trade.instrument.symbol, trade.price
            ),
            other => println!("{other:?}"),
        }
    }
    Ok(())
}
