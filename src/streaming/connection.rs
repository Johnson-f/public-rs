use std::{
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    time::Duration,
};

use chrono::Utc;
use futures_util::{SinkExt, StreamExt};
use reqwest::header::{AUTHORIZATION, HeaderValue, USER_AGENT};
use rustls::{ClientConfig, crypto::aws_lc_rs};
use rustls_platform_verifier::BuilderVerifierExt;
use secrecy::{ExposeSecret, SecretString};
use tokio::{
    net::TcpStream,
    sync::{mpsc, watch},
    time::{Instant, timeout},
};
use tokio_tungstenite::{
    Connector, MaybeTlsStream, WebSocketStream, connect_async_tls_with_config, tungstenite,
    tungstenite::{Message, client::IntoClientRequest, handshake::client::Request},
};
use url::{Url, form_urlencoded};

use crate::{
    client::PublicClient,
    error::{Error, Result},
    http::{APP_NAME, status_error},
    streaming::{CLOSE_TIMEOUT, LiveUpdate, StreamOptions, backoff::Backoff, frames::Reader},
};

const PING: &str = r#"{"action":"ping"}"#;

type Socket = WebSocketStream<MaybeTlsStream<TcpStream>>;

pub(super) struct Connection {
    client: PublicClient,
    url: Url,
    tls: Arc<ClientConfig>,
    accounts: Vec<String>,
    channels: Vec<String>,
    ping_interval: Duration,
    connect_timeout: Duration,
    updates: mpsc::UnboundedSender<Result<LiveUpdate>>,
    is_connected: Arc<AtomicBool>,
    has_connected: bool,
    rejected_token: Option<SecretString>,
    backoff: Backoff,
    reader: Reader,
}

/// Why a connection, or an attempt at one, ended.
#[derive(Default)]
struct Ended {
    reason: String,
    close_code: Option<u16>,
    status: Option<u16>,
    /// Set when trying again would fail the same way.
    fatal: Option<Error>,
}

impl Ended {
    fn because(reason: impl ToString) -> Self {
        Self {
            reason: reason.to_string(),
            ..Self::default()
        }
    }

    fn fatal(error: Error) -> Self {
        Self {
            reason: error.to_string(),
            fatal: Some(error),
            ..Self::default()
        }
    }
}

impl Connection {
    pub fn new(
        client: PublicClient,
        options: StreamOptions,
        accounts: Vec<String>,
        channels: Vec<String>,
        updates: mpsc::UnboundedSender<Result<LiveUpdate>>,
        is_connected: Arc<AtomicBool>,
    ) -> Result<Self> {
        Ok(Self {
            url: stream_url(client.base_url(), &accounts, &channels)?,
            tls: tls_config().map_err(|error| Error::Network(Box::new(error)))?,
            backoff: Backoff::new(&options),
            reader: Reader::new(options.skip_repeats),
            ping_interval: options.ping_interval,
            connect_timeout: options.connect_timeout,
            client,
            accounts,
            channels,
            updates,
            is_connected,
            has_connected: false,
            rejected_token: None,
        })
    }

    /// Runs until `closing` reports that the caller is gone, or until trying
    /// again is pointless.
    pub async fn run(mut self, mut closing: watch::Receiver<()>) {
        loop {
            let opened = tokio::select! {
                _ = closing.changed() => return,
                opened = self.open() => opened,
            };
            let ended = match opened {
                Ok(socket) => match self.serve(socket, &mut closing).await {
                    Some(ended) => ended,
                    None => return,
                },
                Err(ended) => ended,
            };
            let delay = match ended.fatal {
                Some(_) => None,
                None => self.backoff.next_delay(),
            };
            self.report(LiveUpdate::Disconnected {
                reason: ended.reason.clone(),
                close_code: ended.close_code,
                status: ended.status,
                reconnect_in: delay,
            });
            let Some(delay) = delay else {
                let error = ended.fatal.unwrap_or(Error::Disconnected(ended.reason));
                let _ = self.updates.send(Err(error));
                return;
            };
            tokio::select! {
                _ = closing.changed() => return,
                () = tokio::time::sleep(delay) => {}
            }
        }
    }

    async fn open(&mut self) -> std::result::Result<Socket, Ended> {
        let token = match &self.rejected_token {
            Some(rejected) => self.client.replace_token(rejected).await,
            None => self.client.token().await,
        };
        let token = token.map_err(|error| {
            if error.is_temporary() {
                Ended::because(format!("couldn't sign in: {error}"))
            } else {
                Ended::fatal(error)
            }
        })?;
        let request = self.handshake(&token).map_err(Ended::fatal)?;
        let connector = Connector::Rustls(Arc::clone(&self.tls));
        let connecting = connect_async_tls_with_config(request, None, false, Some(connector));
        match timeout(self.connect_timeout, connecting).await {
            Ok(Ok((socket, _))) => {
                self.rejected_token = None;
                Ok(socket)
            }
            Ok(Err(tungstenite::Error::Http(response))) => {
                let body = response.body().as_deref().unwrap_or_default();
                let error = status_error(response.status(), body, None, &[token.expose_secret()]);
                Err(self.refused(response.status().as_u16(), error, token))
            }
            Ok(Err(error)) => Err(Ended::because(error)),
            Err(_) => Err(Ended::because("connecting took too long")),
        }
    }

    fn handshake(&self, token: &SecretString) -> Result<Request> {
        let mut request = self
            .url
            .as_str()
            .into_client_request()
            .map_err(|error| Error::InvalidInput(error.to_string()))?;
        let mut bearer = HeaderValue::from_str(&format!("Bearer {}", token.expose_secret()))
            .map_err(|_| Error::Decode("the access token has odd characters".to_owned()))?;
        bearer.set_sensitive(true);
        let headers = request.headers_mut();
        headers.insert(AUTHORIZATION, bearer);
        headers.insert(USER_AGENT, HeaderValue::from_static(APP_NAME));
        headers.insert("X-App-Version", HeaderValue::from_static(APP_NAME));
        Ok(request)
    }

    fn refused(&mut self, status: u16, error: Error, token: SecretString) -> Ended {
        let was_retried = self.rejected_token.is_some();
        if status == 401 {
            self.rejected_token = Some(token);
        }
        let ended = match status {
            400 | 403 => Ended::fatal(error),
            401 if was_retried => Ended::fatal(error),
            _ => Ended::because(error),
        };
        Ended {
            status: Some(status),
            ..ended
        }
    }

    /// Returns `None` if the caller is gone.
    async fn serve(
        &mut self,
        mut socket: Socket,
        closing: &mut watch::Receiver<()>,
    ) -> Option<Ended> {
        let opened_at = Instant::now();
        self.is_connected.store(true, Ordering::Relaxed);
        self.report(LiveUpdate::Connected {
            accounts: self.accounts.clone(),
            channels: self.channels.clone(),
            is_reconnect: self.has_connected,
            at: Utc::now(),
        });
        self.has_connected = true;
        let ended = tokio::select! {
            _ = closing.changed() => None,
            ended = self.listen(&mut socket) => Some(ended),
        };
        self.is_connected.store(false, Ordering::Relaxed);
        self.backoff.connection_lasted(opened_at.elapsed());
        match ended {
            // The other side may be gone, so don't hold up reconnecting.
            Some(_) => drop(tokio::spawn(hang_up(socket))),
            None => hang_up(socket).await,
        }
        ended
    }

    async fn listen(&mut self, socket: &mut Socket) -> Ended {
        let mut last_heard = Instant::now();
        let mut ping_due = last_heard + self.ping_interval;
        loop {
            tokio::select! {
                message = socket.next() => {
                    last_heard = Instant::now();
                    match message {
                        Some(Ok(Message::Text(text))) => self.handle(text.as_bytes()),
                        Some(Ok(Message::Binary(bytes))) => self.handle(&bytes),
                        Some(Ok(Message::Close(frame))) => {
                            return Ended {
                                reason: frame.as_ref().map_or_else(
                                    || "closed by Public".to_owned(),
                                    |frame| format!("closed by Public: {}", frame.reason),
                                ),
                                close_code: frame.map(|frame| frame.code.into()),
                                ..Ended::default()
                            };
                        }
                        Some(Ok(_)) => {}
                        Some(Err(error)) => return Ended::because(error),
                        None => return Ended::because("the connection ended"),
                    }
                }
                () = tokio::time::sleep_until(ping_due) => {
                    if last_heard.elapsed() > self.ping_interval * 2 {
                        return Ended::because("the connection went silent");
                    }
                    ping_due = Instant::now() + self.ping_interval;
                    match timeout(CLOSE_TIMEOUT, socket.send(Message::text(PING))).await {
                        Ok(Ok(())) => {}
                        Ok(Err(error)) => return Ended::because(error),
                        Err(_) => return Ended::because("the connection is stuck"),
                    }
                }
            }
        }
    }

    fn handle(&mut self, message: &[u8]) {
        if let Some(update) = self.reader.read(message) {
            self.report(update);
        }
    }

    fn report(&self, update: LiveUpdate) {
        let _ = self.updates.send(Ok(update));
    }
}

/// Says goodbye properly, so Public frees one of the account's 5 connections.
async fn hang_up(mut socket: Socket) {
    let _ = timeout(CLOSE_TIMEOUT, async {
        if socket.close(None).await.is_ok() {
            while let Some(Ok(_)) = socket.next().await {}
        }
    })
    .await;
}

fn stream_url(base_url: &Url, accounts: &[String], channels: &[String]) -> Result<Url> {
    let bad_url = || Error::InvalidInput("the base URL can't be used for live updates".to_owned());
    let mut url = base_url.clone();
    let scheme = if url.scheme() == "https" { "wss" } else { "ws" };
    url.set_scheme(scheme).map_err(|()| bad_url())?;
    url.path_segments_mut()
        .map_err(|()| bad_url())?
        .pop_if_empty()
        .push("userapigateway");
    let query = format!(
        "accountIds={}&channels={}",
        comma_list(accounts),
        comma_list(channels)
    );
    url.set_query(Some(&query));
    Ok(url)
}

/// The commas themselves must stay readable, as Public expects.
fn comma_list(items: &[String]) -> String {
    let items: Vec<String> = items
        .iter()
        .map(|item| form_urlencoded::byte_serialize(item.as_bytes()).collect())
        .collect();
    items.join(",")
}

/// Names the encryption library explicitly, so another crate in the same
/// program choosing a different one can't make this panic.
fn tls_config() -> std::result::Result<Arc<ClientConfig>, rustls::Error> {
    let provider = Arc::new(aws_lc_rs::default_provider());
    let config = ClientConfig::builder_with_provider(provider)
        .with_safe_default_protocol_versions()?
        .with_platform_verifier()?
        .with_no_client_auth();
    Ok(Arc::new(config))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn address_uses_wss_and_plain_commas() {
        let base = Url::parse("https://api.public.com/").unwrap();
        let names = |names: &[&str]| names.iter().map(|&n| n.to_owned()).collect::<Vec<_>>();
        let url = stream_url(&base, &names(&["A1", "B&2"]), &names(&["order", "trade"]));
        assert_eq!(
            url.unwrap().as_str(),
            "wss://api.public.com/userapigateway?accountIds=A1,B%262&channels=order,trade"
        );
        let all = stream_url(&base, &names(&["*"]), &names(&["order"])).unwrap();
        assert_eq!(all.query(), Some("accountIds=*&channels=order"));
    }
}
