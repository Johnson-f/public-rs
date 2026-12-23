use std::{fmt, str::FromStr};

use chrono::NaiveDate;
use rust_decimal::Decimal;

use crate::{
    common::invalid,
    error::{Error, Result},
    options::OptionType,
};

/// An option's symbol taken apart: `AAPL261218C00190000` is an Apple call at
/// $190, expiring on 18 December 2026.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OptionSymbol {
    pub root: String,
    pub expiration: NaiveDate,
    pub option_type: OptionType,
    pub strike: Decimal,
}

impl OptionSymbol {
    /// Refuses anything that can't be written as an option symbol.
    pub fn new(
        root: &str,
        expiration: NaiveDate,
        option_type: OptionType,
        strike: Decimal,
    ) -> Result<Self> {
        let symbol = Self {
            root: root.trim().to_uppercase(),
            expiration,
            option_type,
            strike: strike.normalize(),
        };
        match symbol.to_string().parse::<Self>() {
            Ok(parsed) if parsed == symbol => Ok(symbol),
            _ => invalid(format!(
                "no option symbol exists for {root} {expiration} at {strike}"
            )),
        }
    }
}

impl fmt::Display for OptionSymbol {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let letter = match self.option_type {
            OptionType::Call => "C",
            OptionType::Put => "P",
            OptionType::Other(_) => "?",
        };
        let strike = (self.strike * Decimal::ONE_THOUSAND)
            .normalize()
            .to_string();
        let date = self.expiration.format("%y%m%d");
        write!(f, "{}{date}{letter}{strike:0>8}", self.root)
    }
}

impl FromStr for OptionSymbol {
    type Err = Error;

    fn from_str(text: &str) -> Result<Self> {
        let symbol = text.trim().to_uppercase();
        parse(&symbol).ok_or_else(|| {
            Error::InvalidInput(format!(
                "{text:?} isn't an option symbol such as AAPL261218C00190000"
            ))
        })
    }
}

fn parse(symbol: &str) -> Option<OptionSymbol> {
    const AFTER_ROOT: usize = 15;
    if !symbol.is_ascii() || symbol.len() <= AFTER_ROOT {
        return None;
    }
    let (root, rest) = symbol.split_at(symbol.len() - AFTER_ROOT);
    let (date, rest) = rest.split_at(6);
    let (letter, strike) = rest.split_at(1);
    let digits = |text: &str| text.bytes().all(|b| b.is_ascii_digit());
    let root_ok = root.len() <= 6
        && root.starts_with(|c: char| c.is_ascii_uppercase())
        && root.bytes().all(|b| b.is_ascii_alphanumeric());
    if !root_ok || !digits(date) || !digits(strike) {
        return None;
    }
    let number = |range: std::ops::Range<usize>| date.get(range)?.parse::<u32>().ok();
    let year = 2000 + i32::try_from(number(0..2)?).ok()?;
    Some(OptionSymbol {
        root: root.to_owned(),
        expiration: NaiveDate::from_ymd_opt(year, number(2..4)?, number(4..6)?)?,
        option_type: match letter {
            "C" => OptionType::Call,
            "P" => OptionType::Put,
            _ => return None,
        },
        strike: Decimal::new(strike.parse().ok()?, 3).normalize(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn symbols_survive_a_round_trip() {
        for text in [
            "AAPL261218C00190000",
            "F261218P00012500",
            "AAPL1261218C00190000",
            "SPXW270115P05500000",
        ] {
            assert_eq!(text.parse::<OptionSymbol>().unwrap().to_string(), text);
        }
        let option: OptionSymbol = " aapl261218c00190500 ".parse().unwrap();
        assert_eq!(option.root, "AAPL");
        assert_eq!(option.strike, Decimal::new(1905, 1));
        assert_eq!(option.expiration.to_string(), "2026-12-18");
    }

    #[test]
    fn impossible_symbols_are_refused() {
        for text in [
            "",
            "AAPL",
            "AAPL260231C00190000",
            "AAPL261218X00190000",
            "261218C00190000",
            "TOOLONG261218C00190000",
            "AAPL261218C0019000é",
        ] {
            assert!(text.parse::<OptionSymbol>().is_err(), "{text}");
        }
    }

    #[test]
    fn strikes_that_do_not_fit_are_refused() {
        let date = NaiveDate::from_ymd_opt(2026, 12, 18).unwrap();
        let make = |strike: &str| {
            OptionSymbol::new("AAPL", date, OptionType::Call, strike.parse().unwrap())
        };
        assert_eq!(make("190").unwrap().to_string(), "AAPL261218C00190000");
        for strike in ["190.0001", "100000", "-5"] {
            assert!(make(strike).is_err(), "{strike}");
        }
    }
}
