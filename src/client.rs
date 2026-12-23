use std::fmt;
use std::sync::Arc;
use std::time::Duration;

use reqwest::Method;
use secrecy::{ExposeSecret, SecretString};
use serde::de::DeserializeOwned;
use serde_json::Value;

use crate::auth::Auth;
use crate::config::Config;
use crate::error::{Error, Result};
use crate::http::{Http, Request};

/// Reads accounts and prices from Public.com. Cloning is cheap, and clones
/// share the same sign-in.
#[derive(Clone)]
pub struct PublicClient {
    shared: Arc<Shared>,
    account_id: Option<String>,
}

struct Shared {
    http: Http,
    auth: Auth,
}

impl PublicClient {
    /// A client for one account, with the usual settings.
    pub fn new(secret: impl Into<String>, account_id: impl Into<String>) -> Result<Self> {
        Self::builder(secret).account_id(account_id).build()
    }

    /// For changing settings, or when you don't know your account number yet.
    pub fn builder(secret: impl Into<String>) -> PublicClientBuilder {
        PublicClientBuilder {
            config: Config::new(SecretString::from(secret.into())),
        }
    }

    /// A client for another account that shares this one's sign-in.
    #[must_use]
    pub fn with_account(&self, account_id: impl Into<String>) -> Self {
        Self {
            shared: Arc::clone(&self.shared),
            account_id: Some(account_id.into()),
        }
    }

    pub(crate) fn account(&self) -> Result<&str> {
        self.account_id
            .as_deref()
            .filter(|id| !id.trim().is_empty())
            .ok_or_else(|| Error::InvalidInput("no account number was set".to_owned()))
    }

    pub(crate) async fn get<T: DeserializeOwned>(&self, path: &[&str]) -> Result<T> {
        self.request(Request {
            method: Method::GET,
            path,
            body: None,
        })
        .await
    }

    /// For lookups that Public serves over POST. They are retried like a GET.
    pub(crate) async fn post_lookup<T: DeserializeOwned>(
        &self,
        path: &[&str],
        body: Value,
    ) -> Result<T> {
        self.request(Request {
            method: Method::POST,
            path,
            body: Some(body),
        })
        .await
    }

    async fn request<T: DeserializeOwned>(&self, request: Request<'_>) -> Result<T> {
        let Shared { http, auth } = &*self.shared;
        let token = auth.token(http).await?;
        match send(http, &request, &token).await {
            Err(Error::Unauthorized(_)) => {
                let token = auth.replace(http, &token).await?;
                send(http, &request, &token).await
            }
            result => result,
        }
    }
}

async fn send<T: DeserializeOwned>(
    http: &Http,
    request: &Request<'_>,
    token: &SecretString,
) -> Result<T> {
    let token = token.expose_secret();
    http.send(request, Some(token), &[token]).await
}

impl fmt::Debug for PublicClient {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("PublicClient")
            .field("account_id", &self.account_id)
            .finish_non_exhaustive()
    }
}

/// Settings for a [`PublicClient`].
#[derive(Clone, Debug)]
#[must_use]
pub struct PublicClientBuilder {
    config: Config,
}

impl PublicClientBuilder {
    /// The account that portfolio and price requests use.
    pub fn account_id(mut self, account_id: impl Into<String>) -> Self {
        self.config.account_id = Some(account_id.into());
        self
    }

    /// How long each access token lasts, from 5 to 1440 minutes. Default: 15.
    pub fn token_minutes(mut self, minutes: u32) -> Self {
        self.config.token_minutes = minutes;
        self
    }

    /// Where to send requests. Must be `https`, except on this computer.
    pub fn base_url(mut self, url: impl Into<String>) -> Self {
        self.config.base_url = url.into();
        self
    }

    /// The longest one attempt may take. Default: 30 seconds.
    pub fn timeout(mut self, timeout: Duration) -> Self {
        self.config.timeout = timeout;
        self
    }

    /// Extra attempts after a temporary failure. Default: 3.
    pub fn max_retries(mut self, retries: u32) -> Self {
        self.config.max_retries = retries;
        self
    }

    /// The wait before the first retry; it doubles each time. Default: 0.3 seconds.
    pub fn retry_delay(mut self, delay: Duration) -> Self {
        self.config.retry_delay = delay;
        self
    }

    /// Checks the settings. Nothing is sent until the first request.
    pub fn build(self) -> Result<PublicClient> {
        let base_url = self.config.validate()?;
        Ok(PublicClient {
            shared: Arc::new(Shared {
                http: Http::new(&self.config, base_url)?,
                auth: Auth::new(self.config.secret, self.config.token_minutes),
            }),
            account_id: self.config.account_id,
        })
    }
}
