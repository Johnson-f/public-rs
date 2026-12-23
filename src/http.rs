use std::time::{Duration, SystemTime};

use reqwest::{Client, Method, Response, StatusCode, header, redirect};
use serde::de::DeserializeOwned;
use serde_json::Value;
use url::Url;

use crate::config::Config;
use crate::error::{ApiError, Error, Result};

const LONGEST_WAIT: Duration = Duration::from_secs(60);
const LONGEST_MESSAGE: usize = 500;
const APP_NAME: &str = concat!("public-rs/", env!("CARGO_PKG_VERSION"));

pub(crate) struct Http {
    client: Client,
    base_url: Url,
    max_retries: u32,
    retry_delay: Duration,
}

/// Every request is retried, so only describe requests that are safe to repeat.
pub(crate) struct Request<'a> {
    pub method: Method,
    pub path: &'a [&'a str],
    pub body: Option<Value>,
}

impl Http {
    pub fn new(config: &Config, base_url: Url) -> Result<Self> {
        let mut headers = header::HeaderMap::new();
        headers.insert("X-App-Version", header::HeaderValue::from_static(APP_NAME));
        let client = Client::builder()
            .user_agent(APP_NAME)
            .default_headers(headers)
            .timeout(config.timeout)
            .redirect(redirect::Policy::none())
            .build()
            .map_err(network_error)?;
        Ok(Self {
            client,
            base_url,
            max_retries: config.max_retries,
            retry_delay: config.retry_delay,
        })
    }

    /// Sends a request, retrying temporary failures. `secrets` are removed
    /// from any error message Public sends back.
    pub async fn send<T: DeserializeOwned>(
        &self,
        request: &Request<'_>,
        token: Option<&str>,
        secrets: &[&str],
    ) -> Result<T> {
        let mut attempt = 0;
        loop {
            let error = match self.send_once(request, token, secrets).await {
                Ok(body) => {
                    return serde_json::from_slice(&body).map_err(|e| Error::Decode(e.to_string()));
                }
                Err(error) => error,
            };
            if attempt >= self.max_retries || !is_temporary(&error) {
                return Err(error);
            }
            tokio::time::sleep(self.wait_before_retry(&error, attempt)).await;
            attempt += 1;
        }
    }

    async fn send_once(
        &self,
        request: &Request<'_>,
        token: Option<&str>,
        secrets: &[&str],
    ) -> Result<Vec<u8>> {
        let mut builder = self
            .client
            .request(request.method.clone(), self.url(request.path)?);
        if let Some(token) = token {
            builder = builder.bearer_auth(token);
        }
        if let Some(body) = &request.body {
            builder = builder.json(body);
        }
        let response = builder.send().await.map_err(network_error)?;
        let status = response.status();
        let retry_after = retry_after(&response);
        let body = response.bytes().await.map_err(network_error)?;
        if status.is_success() {
            return Ok(body.into());
        }
        Err(status_error(status, &body, retry_after, secrets))
    }

    fn url(&self, path: &[&str]) -> Result<Url> {
        let mut url = self.base_url.clone();
        url.path_segments_mut()
            .map_err(|()| Error::InvalidInput("the base URL can't have a path".to_owned()))?
            .pop_if_empty()
            .extend(path);
        Ok(url)
    }

    fn wait_before_retry(&self, error: &Error, attempt: u32) -> Duration {
        let backoff = self
            .retry_delay
            .saturating_mul(2_u32.saturating_pow(attempt));
        let wait = match error {
            Error::RateLimited {
                retry_after: Some(requested),
                ..
            } => backoff.max(*requested),
            _ => backoff,
        };
        wait.min(LONGEST_WAIT)
    }
}

fn is_temporary(error: &Error) -> bool {
    match error {
        Error::RateLimited { .. } | Error::Network(_) => true,
        Error::Server(error) => matches!(error.status, 500 | 502 | 503 | 504),
        _ => false,
    }
}

fn network_error(error: reqwest::Error) -> Error {
    Error::Network(Box::new(error.without_url()))
}

fn retry_after(response: &Response) -> Option<Duration> {
    let value = response.headers().get(header::RETRY_AFTER)?.to_str().ok()?;
    parse_retry_after(value.trim(), SystemTime::now())
}

fn parse_retry_after(value: &str, now: SystemTime) -> Option<Duration> {
    if let Ok(seconds) = value.parse() {
        return Some(Duration::from_secs(seconds));
    }
    let date = httpdate::parse_http_date(value).ok()?;
    Some(date.duration_since(now).unwrap_or_default())
}

fn status_error(
    status: StatusCode,
    body: &[u8],
    retry_after: Option<Duration>,
    secrets: &[&str],
) -> Error {
    let json: Option<Value> = serde_json::from_slice(body).ok();
    let error = ApiError {
        status: status.as_u16(),
        message: hide(&error_message(json.as_ref(), body), secrets)
            .chars()
            .take(LONGEST_MESSAGE)
            .collect(),
        code: json
            .as_ref()
            .and_then(|json| json.get("errorCode"))
            .and_then(readable)
            .map(|code| hide(&code, secrets)),
    };
    match status.as_u16() {
        400 => Error::BadRequest(error),
        401 => Error::Unauthorized(error),
        404 => Error::NotFound(error),
        429 => Error::RateLimited { error, retry_after },
        500..=599 => Error::Server(error),
        _ => Error::Api(error),
    }
}

fn error_message(json: Option<&Value>, body: &[u8]) -> String {
    let from_json = json.and_then(|json| {
        ["message", "error", "detail", "errors"]
            .iter()
            .find_map(|key| json.get(key).and_then(readable))
    });
    let text = String::from_utf8_lossy(body);
    match from_json {
        Some(message) => message,
        None if text.trim().is_empty() => "no explanation given".to_owned(),
        None => text.trim().to_owned(),
    }
}

fn readable(value: &Value) -> Option<String> {
    match value {
        Value::Null => None,
        Value::String(text) if text.trim().is_empty() => None,
        Value::String(text) => Some(text.clone()),
        other => Some(other.to_string()),
    }
}

fn hide(text: &str, secrets: &[&str]) -> String {
    secrets.iter().fold(text.to_owned(), |text, secret| {
        text.replace(secret, "[hidden]")
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn http() -> Http {
        let config = Config::new("secret".into());
        let url = config.validate().unwrap();
        Http::new(&config, url).unwrap()
    }

    fn rate_limited(seconds: u64) -> Error {
        status_error(
            StatusCode::TOO_MANY_REQUESTS,
            b"",
            Some(Duration::from_secs(seconds)),
            &[],
        )
    }

    #[test]
    fn retry_after_accepts_seconds_and_dates() {
        let now = httpdate::parse_http_date("Wed, 23 Dec 2026 10:00:00 GMT").unwrap();
        let parse = |value| parse_retry_after(value, now);
        assert_eq!(parse("7"), Some(Duration::from_secs(7)));
        assert_eq!(
            parse("Wed, 23 Dec 2026 10:00:05 GMT"),
            Some(Duration::from_secs(5))
        );
        assert_eq!(parse("Wed, 23 Dec 2026 09:00:00 GMT"), Some(Duration::ZERO));
        assert_eq!(parse("soon"), None);
    }

    #[test]
    fn waits_double_and_stop_at_a_minute() {
        let http = http();
        let server_error = status_error(StatusCode::BAD_GATEWAY, b"", None, &[]);
        let wait = |attempt| http.wait_before_retry(&server_error, attempt);
        assert_eq!(wait(0), Duration::from_millis(300));
        assert_eq!(wait(1), Duration::from_millis(600));
        assert_eq!(wait(2), Duration::from_millis(1200));
        assert_eq!(wait(u32::MAX), Duration::from_secs(60));
        assert_eq!(
            http.wait_before_retry(&rate_limited(5), 0),
            Duration::from_secs(5)
        );
        assert_eq!(
            http.wait_before_retry(&rate_limited(3600), 0),
            Duration::from_secs(60)
        );
    }

    #[test]
    fn secrets_are_removed_from_messages_and_codes() {
        let body = br#"{"message":"bad key abc123","errorCode":"abc123"}"#;
        let error = status_error(StatusCode::UNAUTHORIZED, body, None, &["abc123"]);
        assert!(!format!("{error} {error:?}").contains("abc123"));
    }
}
