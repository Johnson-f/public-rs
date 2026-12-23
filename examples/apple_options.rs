//! Watches the Apple call option with a strike about $1 above the current
//! price. Uses the nearest expiration date unless you name another:
//! `cargo run --example apple_options -- 2027-01-15`. Press Ctrl+C to stop.

mod setup;

use std::{env, error::Error, time::Duration};

use chrono::NaiveDate;
use public_rs::{
    Decimal, Instrument, PublicClient, chrono,
    quote::{PriceEvent, Quote},
};
use setup::dollars;

#[tokio::main]
async fn main() -> Result<(), Box<dyn Error>> {
    let client = setup::client().await?;
    let apple = Instrument::equity("AAPL");

    let quotes = client.get_quotes(std::slice::from_ref(&apple)).await?;
    let price = quotes
        .first()
        .and_then(|quote| quote.last)
        .ok_or("Public has no price for Apple right now.")?;
    let expiration = choose_expiration(&client, &apple).await?;
    let chain = client.get_option_chain(&apple, expiration).await?;
    let (strike, call) = call_one_dollar_above(&chain.calls, price)
        .ok_or("That date has no calls above Apple's price.")?;

    println!("Apple is at ${price}.");
    println!(
        "Watching {}: the ${strike} call ending {expiration}.",
        call.instrument.symbol
    );
    print_prices(call);

    let option = Instrument::option(&call.instrument.symbol);
    let mut prices = client.watch_prices(&[option], Duration::from_secs(1))?;
    while let Some(event) = prices.next().await {
        match event {
            PriceEvent::Changed(change) => print_prices(&change.new),
            PriceEvent::Struggling(error) => println!("Having trouble: {error}"),
            other => println!("{other:?}"),
        }
    }
    Ok(())
}

async fn choose_expiration(
    client: &PublicClient,
    instrument: &Instrument,
) -> Result<NaiveDate, Box<dyn Error>> {
    let dates = client.get_option_expirations(instrument).await?.expirations;
    let Some(wanted) = env::args().nth(1) else {
        return Ok(dates.into_iter().min().ok_or("Apple has no options.")?);
    };
    let wanted: NaiveDate = wanted
        .parse()
        .map_err(|_| "Write the date like 2027-01-15.")?;
    if dates.contains(&wanted) {
        return Ok(wanted);
    }
    let choices: Vec<String> = dates.iter().map(NaiveDate::to_string).collect();
    Err(format!(
        "No options end on {wanted}. Choose from: {}",
        choices.join(", ")
    )
    .into())
}

/// The call above `price` whose strike is closest to `price` plus $1.
fn call_one_dollar_above(calls: &[Quote], price: Decimal) -> Option<(Decimal, &Quote)> {
    let target = price + Decimal::ONE;
    calls
        .iter()
        .filter_map(|call| Some((call.option_details.as_ref()?.strike_price, call)))
        .filter(|(strike, _)| *strike > price)
        .min_by_key(|(strike, _)| (*strike - target).abs())
}

fn print_prices(quote: &Quote) {
    println!(
        "bid {}, ask {}, last {}",
        dollars(quote.bid),
        dollars(quote.ask),
        dollars(quote.last)
    );
}
