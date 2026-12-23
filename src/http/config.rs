use std::time::Duration;

use secrecy::{ExposeSecret, SecretString};
use url::{Host, Url};

use crate::error::{Error, Result};

const PRODUCTION_URL: &str = "https://api.public.com";

#[derive(Clone, Debug)]
pub(crate) struct Config {
    pub secret: SecretString,
    pub account_id: Option<String>,
    pub token_minutes: u32,
    pub base_url: String,
    pub timeout: Duration,
    pub max_retries: u32,
    pub retry_delay: Duration,
}

impl Config {
    pub fn new(secret: SecretString) -> Self {
        Self {
            secret,
            account_id: None,
            token_minutes: 15,
            base_url: PRODUCTION_URL.to_owned(),
            timeout: Duration::from_secs(30),
            max_retries: 3,
            retry_delay: Duration::from_millis(300),
        }
    }

    /// Checks every setting and returns the parsed base URL.
    pub fn validate(&self) -> Result<Url> {
        if self.secret.expose_secret().trim().is_empty() {
            return Err(invalid("the secret key is blank"));
        }
        if !(5..=1440).contains(&self.token_minutes) {
            return Err(invalid("token_minutes must be between 5 and 1440"));
        }
        if self
            .account_id
            .as_ref()
            .is_some_and(|id| id.trim().is_empty())
        {
            return Err(invalid("the account number is blank"));
        }
        let url = Url::parse(&self.base_url).map_err(|e| invalid(&format!("bad base URL: {e}")))?;
        if url.scheme() == "https" || (url.scheme() == "http" && is_this_computer(&url)) {
            Ok(url)
        } else {
            Err(invalid("the base URL must start with https://"))
        }
    }
}

fn is_this_computer(url: &Url) -> bool {
    match url.host() {
        Some(Host::Domain(name)) => name == "localhost",
        Some(Host::Ipv4(ip)) => ip.is_loopback(),
        Some(Host::Ipv6(ip)) => ip.is_loopback(),
        None => false,
    }
}

fn invalid(message: &str) -> Error {
    Error::InvalidInput(message.to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn config() -> Config {
        Config::new("top-secret".into())
    }

    fn is_refused(config: Config) -> bool {
        matches!(config.validate(), Err(Error::InvalidInput(_)))
    }

    #[test]
    fn defaults_point_at_public() {
        assert_eq!(
            config().validate().unwrap().as_str(),
            "https://api.public.com/"
        );
    }

    #[test]
    fn blank_values_are_refused() {
        assert!(is_refused(Config::new("  ".into())));
        assert!(is_refused(Config {
            account_id: Some(" ".into()),
            ..config()
        }));
    }

    #[test]
    fn token_minutes_have_limits() {
        for (token_minutes, refused) in [(4, true), (5, false), (1440, false), (1441, true)] {
            let config = Config {
                token_minutes,
                ..config()
            };
            assert_eq!(is_refused(config), refused, "{token_minutes}");
        }
    }

    #[test]
    fn only_https_or_this_computer() {
        for (url, refused) in [
            ("http://example.com", true),
            ("http://127.0.0.1.example.com", true),
            ("ftp://127.0.0.1", true),
            ("nonsense", true),
            ("https://example.com", false),
            ("http://127.0.0.1:8080", false),
            ("http://localhost:8080", false),
            ("http://[::1]:8080", false),
        ] {
            let config = Config {
                base_url: url.into(),
                ..config()
            };
            assert_eq!(is_refused(config), refused, "{url}");
        }
    }

    #[test]
    fn debug_hides_the_secret() {
        assert!(!format!("{:?}", config()).contains("top-secret"));
    }
}
