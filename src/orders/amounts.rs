use crate::{
    common::{InstrumentType, invalid},
    error::Result,
    orders::request::{Expiry, OrderKind, OrderSize},
};
use chrono::{DateTime, Duration, SecondsFormat, Utc};
use rust_decimal::Decimal;
use sonic_rs::{Value, json};

const LONGEST_EXPIRY_DAYS: i64 = 90;

/// At least `places` decimals, as Public expects, but never fewer digits than
/// the caller gave.
fn with_decimals(value: Decimal, places: u32) -> String {
    let mut value = value.normalize();
    if value.scale() < places {
        value.rescale(places);
    }
    value.to_string()
}

pub(super) fn price_text(price: Decimal) -> String {
    with_decimals(price, 2)
}

pub(super) fn quantity_text(quantity: Decimal, instrument_type: Option<&InstrumentType>) -> String {
    let places = match instrument_type {
        Some(InstrumentType::EventContract) => 2,
        _ => 5,
    };
    with_decimals(quantity, places)
}

pub(super) fn is_in_cents(value: Decimal) -> bool {
    value.normalize().scale() <= 2
}

pub(super) fn check_price(what: &str, price: Decimal) -> Result<()> {
    if price <= Decimal::ZERO {
        return invalid(format!("the {what} must be above zero, not {price}"));
    }
    Ok(())
}

pub(super) fn check_size(size: OrderSize) -> Result<()> {
    match size {
        OrderSize::Quantity(quantity) if quantity <= Decimal::ZERO => {
            invalid(format!("the quantity must be above zero, not {quantity}"))
        }
        OrderSize::Amount(amount) if amount <= Decimal::ZERO => {
            invalid(format!("the amount must be above zero, not {amount}"))
        }
        OrderSize::Amount(amount) if !is_in_cents(amount) => {
            invalid(format!("the amount must be in whole cents, not {amount}"))
        }
        _ => Ok(()),
    }
}

pub(super) fn check_kind(kind: OrderKind) -> Result<()> {
    let (limit, stop) = kind.prices();
    if let Some(price) = limit {
        check_price("limit price", price)?;
    }
    if let Some(price) = stop {
        check_price("stop price", price)?;
    }
    Ok(())
}

pub(super) fn check_expiry(expiry: Expiry, now: DateTime<Utc>) -> Result<()> {
    let Expiry::GoodTill(time) = expiry else {
        return Ok(());
    };
    if time <= now {
        return invalid(format!("the expiry {time} is in the past"));
    }
    if time > now + Duration::days(LONGEST_EXPIRY_DAYS) {
        return invalid(format!(
            "the expiry can be at most {LONGEST_EXPIRY_DAYS} days away"
        ));
    }
    Ok(())
}

pub(super) fn expiry_json(expiry: Expiry) -> Value {
    match expiry {
        Expiry::Day => json!({ "timeInForce": "DAY" }),
        Expiry::GoodTill(time) => json!({
            "timeInForce": "GTD",
            "expirationTime": time.to_rfc3339_opts(SecondsFormat::Secs, true),
        }),
    }
}

pub(super) fn add_kind(body: &mut Value, kind: OrderKind) {
    body["orderType"] = json!(kind.name());
    let (limit, stop) = kind.prices();
    if let Some(price) = limit {
        body["limitPrice"] = json!(price_text(price));
    }
    if let Some(price) = stop {
        body["stopPrice"] = json!(price_text(price));
    }
}

pub(super) fn add_size(
    body: &mut Value,
    size: OrderSize,
    instrument_type: Option<&InstrumentType>,
) {
    match size {
        OrderSize::Quantity(quantity) => {
            body["quantity"] = json!(quantity_text(quantity, instrument_type));
        }
        OrderSize::Amount(amount) => body["amount"] = json!(price_text(amount)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dec(text: &str) -> Decimal {
        text.parse().unwrap()
    }

    #[test]
    fn numbers_are_padded_but_never_rounded() {
        for (given, sent) in [
            ("227.5", "227.50"),
            ("10", "10.00"),
            ("0.1234", "0.1234"),
            ("0.00001234", "0.00001234"),
            ("1.50000", "1.50"),
            ("-2.5", "-2.50"),
        ] {
            assert_eq!(price_text(dec(given)), sent);
        }
        let quantity = |text| quantity_text(dec(text), None);
        assert_eq!(quantity("10"), "10.00000");
        assert_eq!(quantity("0.000001"), "0.000001");
        assert_eq!(
            quantity_text(dec("1"), Some(&InstrumentType::EventContract)),
            "1.00"
        );
    }

    #[test]
    fn expiry_must_be_within_90_days() {
        let now = Utc::now();
        let check = |days| check_expiry(Expiry::GoodTill(now + Duration::days(days)), now).is_ok();
        assert!(check(1) && check(89) && check(90));
        assert!(!check(91) && !check(0) && !check(-1));
        assert!(check_expiry(Expiry::Day, now).is_ok());
    }

    #[test]
    fn expiry_is_sent_in_utc() {
        let time = "2026-12-28T02:00:28-05:00".parse::<DateTime<chrono::FixedOffset>>();
        let expiry = Expiry::GoodTill(time.unwrap().to_utc());
        assert_eq!(
            expiry_json(expiry),
            json!({ "timeInForce": "GTD", "expirationTime": "2026-12-28T07:00:28Z" })
        );
    }
}
