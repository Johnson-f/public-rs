use chrono::{DateTime, SecondsFormat, Utc};

use crate::error::{Error, Result};

pub(crate) fn invalid<T>(message: impl Into<String>) -> Result<T> {
    Err(Error::InvalidInput(message.into()))
}

pub(crate) fn time_text(time: DateTime<Utc>) -> String {
    time.to_rfc3339_opts(SecondsFormat::Secs, false)
}

/// Trims a name that goes into a web address. Dots are refused because they
/// would point the address somewhere else.
pub(crate) fn required<'a>(what: &str, value: &'a str) -> Result<&'a str> {
    match value.trim() {
        "" => invalid(format!("{what} is blank")),
        "." | ".." => invalid(format!("{what} can't be {value:?}")),
        value => Ok(value),
    }
}
