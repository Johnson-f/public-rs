use std::time::{Duration, SystemTime};

use reqwest::Method;
use secrecy::{ExposeSecret, SecretString};
use serde::Deserialize;
use sonic_rs::json;
use tokio::sync::Mutex;

use crate::{
    error::{Error, Result},
    http::{Http, Query, Request, decode},
};

type Clock = Box<dyn Fn() -> SystemTime + Send + Sync>;

/// Swaps the secret key for a temporary access token and reuses it.
pub(crate) struct Auth {
    secret: SecretString,
    token_minutes: u32,
    current: Mutex<Option<Token>>,
    clock: Clock,
}

struct Token {
    value: SecretString,
    requested_at: SystemTime,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct TokenResponse {
    access_token: Option<SecretString>,
}

impl Auth {
    pub fn new(secret: SecretString, token_minutes: u32) -> Self {
        Self {
            secret,
            token_minutes,
            current: Mutex::new(None),
            clock: Box::new(SystemTime::now),
        }
    }

    pub async fn token(&self, http: &Http) -> Result<SecretString> {
        self.token_unless(http, |token| !self.is_fresh(token)).await
    }

    /// Gets a token to use instead of `rejected`. If another request already
    /// replaced it, that newer token is returned.
    pub async fn replace(&self, http: &Http, rejected: &SecretString) -> Result<SecretString> {
        self.token_unless(http, |token| {
            token.value.expose_secret() == rejected.expose_secret()
        })
        .await
    }

    /// Holds the lock while signing in, so simultaneous requests share one sign-in.
    async fn token_unless(
        &self,
        http: &Http,
        unusable: impl Fn(&Token) -> bool,
    ) -> Result<SecretString> {
        let mut current = self.current.lock().await;
        if let Some(token) = current.as_ref().filter(|token| !unusable(token)) {
            return Ok(token.value.clone());
        }
        let token = self.sign_in(http).await?;
        let value = token.value.clone();
        *current = Some(token);
        Ok(value)
    }

    fn is_fresh(&self, token: &Token) -> bool {
        let usable_for = Duration::from_secs(u64::from(self.token_minutes) * 60) * 4 / 5;
        (self.clock)()
            .duration_since(token.requested_at)
            .is_ok_and(|age| age < usable_for)
    }

    async fn sign_in(&self, http: &Http) -> Result<Token> {
        let secret = self.secret.expose_secret();
        let requested_at = (self.clock)();
        let request = Request {
            method: Method::POST,
            path: &["userapiauthservice", "personal", "access-tokens"],
            query: Query::default(),
            body: Some(json!({ "secret": secret, "validityInMinutes": self.token_minutes })),
        };
        let body = http.send(&request, None, &[secret]).await.result?;
        let response: TokenResponse = decode(&body)?;
        let value = response
            .access_token
            .filter(|token| !token.expose_secret().is_empty())
            .ok_or_else(|| Error::Decode("the sign-in answer had no accessToken".to_owned()))?;
        Ok(Token {
            value,
            requested_at,
        })
    }
}

#[cfg(test)]
mod tests {
    use std::sync::{
        Arc,
        atomic::{AtomicU64, Ordering},
    };

    use wiremock::{Mock, MockServer, ResponseTemplate, matchers::method};

    use super::*;
    use crate::http::Config;

    #[tokio::test]
    async fn token_is_replaced_after_80_percent_of_its_life() {
        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({ "accessToken": "t" })))
            .mount(&server)
            .await;
        let config = Config {
            base_url: server.uri(),
            ..Config::new("secret".into())
        };
        let http = Http::new(&config, config.validate().unwrap()).unwrap();

        let seconds = Arc::new(AtomicU64::new(1_000_000));
        let clock = seconds.clone();
        let auth = Auth {
            clock: Box::new(move || {
                SystemTime::UNIX_EPOCH + Duration::from_secs(clock.load(Ordering::SeqCst))
            }),
            ..Auth::new("secret".into(), 5)
        };

        for (at_second, expected_sign_ins) in [(0, 1), (239, 1), (240, 2), (479, 2), (480, 3)] {
            seconds.store(1_000_000 + at_second, Ordering::SeqCst);
            auth.token(&http).await.unwrap();
            let sign_ins = server.received_requests().await.unwrap().len();
            assert_eq!(sign_ins, expected_sign_ins, "after {at_second} seconds");
        }
    }
}
