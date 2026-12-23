//! Shows what buying one share of Apple would cost. Buys nothing.

mod setup;

use std::error::Error;

use public_rs::{
    Instrument,
    orders::{OrderKind, OrderRequest, OrderSize},
};
use setup::dollars;

#[tokio::main]
async fn main() -> Result<(), Box<dyn Error>> {
    let client = setup::client().await?;
    let order = OrderRequest::buy(
        Instrument::equity("AAPL"),
        OrderSize::Quantity(1.into()),
        OrderKind::Market,
    );
    // Skips the account check, so this also works with an empty account.
    let estimate = client.estimate_order_what_if(&order).await?;
    println!("One share of Apple, only an estimate:");
    println!("  Price:      {}", dollars(Some(estimate.order_value)));
    println!("  Commission: {}", dollars(estimate.estimated_commission));
    println!("  Total:      {}", dollars(estimate.estimated_cost));
    Ok(())
}
