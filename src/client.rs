use std::{fmt, sync::Arc, time::Duration};

use reqwest::Method;
use secrecy::{ExposeSecret, SecretString};
use serde::de::DeserializeOwned;
use sonic_rs::Value;
use url::Url;

use crate::{
    error::{Error, Result},
    http::{Auth, Config, Http, Query, Request, Sent, decode},
};

/// Talks to Public.com. Cloning is cheap, and clones
/// share the same sign-in.
#[derive(Clone)]
pub struct PublicClient {
    shared: Arc<Shared>,
    account_id: Option<String>,
}

struct Shared {
    base_url: Url,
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
        self.get_with(path, Query::default()).await
    }

    pub(crate) async fn get_with<T: DeserializeOwned>(
        &self,
        path: &[&str],
        query: Query,
    ) -> Result<T> {
        let request = Request {
            method: Method::GET,
            path,
            query,
            body: None,
        };
        decode(&self.send(&request).await.result?)
    }

    /// For lookups that Public serves over POST.
    pub(crate) async fn post_lookup<T: DeserializeOwned>(
        &self,
        path: &[&str],
        body: Value,
    ) -> Result<T> {
        let request = Request {
            method: Method::POST,
            path,
            query: Query::default(),
            body: Some(body),
        };
        decode(&self.send(&request).await.result?)
    }

    /// For requests that change something. `id` must be what makes repeating
    /// the request harmless. If the outcome is unknown, the error says so.
    pub(crate) async fn change(
        &self,
        method: Method,
        path: &[&str],
        body: Option<Value>,
        id: &str,
    ) -> Result<Vec<u8>> {
        let request = Request {
            method,
            path,
            query: Query::default(),
            body,
        };
        let sent = self.send(&request).await;
        match sent.result {
            Err(source) if sent.unclear => Err(unconfirmed(id, source)),
            result => result,
        }
    }

    async fn send(&self, request: &Request<'_>) -> Sent {
        let Shared { http, auth, .. } = &*self.shared;
        let token = match auth.token(http).await {
            Ok(token) => token,
            Err(error) => return not_sent(error),
        };
        let first = send_with(http, request, &token).await;
        if !matches!(first.result, Err(Error::Unauthorized(_))) {
            return first;
        }
        let mut second = match auth.replace(http, &token).await {
            Ok(token) => send_with(http, request, &token).await,
            Err(error) => not_sent(error),
        };
        second.unclear |= first.unclear;
        second
    }

    pub(crate) fn account_if_set(&self) -> Option<&str> {
        self.account_id.as_deref()
    }

    pub(crate) fn base_url(&self) -> &Url {
        &self.shared.base_url
    }

    pub(crate) async fn token(&self) -> Result<SecretString> {
        self.shared.auth.token(&self.shared.http).await
    }

    pub(crate) async fn replace_token(&self, rejected: &SecretString) -> Result<SecretString> {
        self.shared.auth.replace(&self.shared.http, rejected).await
    }
}

pub(crate) fn unconfirmed(id: &str, source: Error) -> Error {
    Error::Unconfirmed {
        id: id.to_owned(),
        source: Box::new(source),
    }
}

fn not_sent(error: Error) -> Sent {
    Sent {
        result: Err(error),
        unclear: false,
    }
}

async fn send_with(http: &Http, request: &Request<'_>, token: &SecretString) -> Sent {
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
    /// The account to use.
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
                http: Http::new(&self.config, base_url.clone())?,
                base_url,
                auth: Auth::new(self.config.secret, self.config.token_minutes),
            }),
            account_id: self.config.account_id,
        })
    }
}
