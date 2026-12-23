//! Places a REAL order with real money, after showing the cost and asking.
//!
//!     cargo run --example place_order -- AAPL 1 100.00
//!
//! buys 1 share of Apple for at most $100. If it hasn't filled after 30
//! seconds, the rest is cancelled.

mod setup;

use std::{error::Error, io, io::Write, time::Duration};

use public_rs::{
    Error as PublicError, Instrument, Wait,
    orders::{OrderKind, OrderRequest, OrderSize},
};
use setup::dollars;

#[tokio::main]
async fn main() -> Result<(), Box<dyn Error>> {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let [symbol, quantity, price] = arguments.as_slice() else {
        return Err("Give a symbol, a number of shares and the most you'll pay: AAPL 1 100".into());
    };
    let symbol = symbol.to_uppercase();
    let order = OrderRequest::buy(
        Instrument::equity(&symbol),
        OrderSize::Quantity(quantity.parse()?),
        OrderKind::Limit {
            price: price.parse()?,
        },
    );

    let client = setup::client().await?;
    let estimate = client.estimate_order(&order).await?;
    println!("Buy {quantity} {symbol} for at most ${price} each.");
    println!("Estimated total: {}", dollars(estimate.estimated_cost));
    print!("This uses REAL MONEY. Type {symbol} to buy, or anything else to stop: ");
    io::stdout().flush()?;
    let mut answer = String::new();
    io::stdin().read_line(&mut answer)?;
    if answer.trim() != symbol {
        println!("Stopped. Nothing was sent.");
        return Ok(());
    }

    println!("Sending order {}", order.id());
    let placed = match client.place_order(&order).await {
        Ok(placed) => placed,
        Err(PublicError::Unconfirmed { id, source }) => {
            println!("The connection failed ({source}).");
            println!("The order MAY EXIST. Check the Public app for {id} before trying again.");
            return Ok(());
        }
        Err(error) => return Err(error.into()),
    };

    let half_a_minute = Wait::up_to(Duration::from_secs(30));
    let ended = match placed.wait_until_final(half_a_minute).await {
        Err(PublicError::TimedOut { .. }) => {
            println!("Not filled after 30 seconds. Cancelling.");
            placed.cancel().await?;
            placed.wait_until_final(half_a_minute).await
        }
        ended => ended,
    };
    match ended {
        Ok(order) => println!(
            "The order ended as {}. Shares bought: {}",
            order.status,
            order.filled_quantity.unwrap_or_default()
        ),
        Err(error) => println!(
            "Couldn't see how it ended ({error}). Check the Public app for order {}.",
            placed.id()
        ),
    }
    Ok(())
}
