use std::{
    collections::VecDeque,
    sync::{Arc, Mutex},
    time::Duration,
};

use futures_util::{SinkExt, StreamExt};
use public_rs::{
    Error, PublicClient,
    orders::OrderStatus,
    streaming::{LiveUpdate, LiveUpdates, StreamOptions},
};
use rust_decimal::dec;
use serde_json::{Value, json};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::{TcpListener, TcpStream},
    sync::mpsc,
    time::timeout,
};
use tokio_tungstenite::{
    WebSocketStream,
    tungstenite::{
        Message,
        handshake::server::{ErrorResponse, Request, Response},
    },
};

type Socket = WebSocketStream<TcpStream>;

const PATIENCE: Duration = Duration::from_secs(5);

/// Signs people in and accepts live connections. `refusals` are the statuses
/// for the next sign-ins and connections, in order.
struct Server {
    address: String,
    connections: mpsc::UnboundedReceiver<Socket>,
    handshakes: Arc<Mutex<Vec<(String, String)>>>,
}

#[derive(Clone, Default)]
struct Script {
    sign_ins: Arc<Mutex<VecDeque<u16>>>,
    connections: Arc<Mutex<VecDeque<u16>>>,
}

impl Script {
    fn new(sign_ins: &[u16], connections: &[u16]) -> Self {
        Self {
            sign_ins: Arc::new(Mutex::new(sign_ins.iter().copied().collect())),
            connections: Arc::new(Mutex::new(connections.iter().copied().collect())),
        }
    }
}

impl Server {
    async fn start(script: Script) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = format!("http://{}", listener.local_addr().unwrap());
        let (sender, connections) = mpsc::unbounded_channel();
        let handshakes = Arc::new(Mutex::new(Vec::new()));
        let seen = Arc::clone(&handshakes);
        tokio::spawn(async move {
            let mut tokens = 0;
            while let Ok((mut socket, _)) = listener.accept().await {
                let mut start = [0; 4];
                socket.peek(&mut start).await.unwrap();
                if &start == b"POST" {
                    let refusal = script.sign_ins.lock().unwrap().pop_front();
                    tokens += usize::from(refusal.is_none());
                    sign_in(&mut socket, refusal, tokens).await;
                    continue;
                }
                let refusal = script.connections.lock().unwrap().pop_front();
                #[allow(clippy::result_large_err, reason = "the library sets this type")]
                let check = |request: &Request, response: Response| {
                    let token = request.headers()["authorization"].to_str().unwrap();
                    seen.lock()
                        .unwrap()
                        .push((request.uri().to_string(), token.to_owned()));
                    match refusal {
                        None => Ok(response),
                        Some(status) => {
                            let mut error = ErrorResponse::new(Some(format!("no: {token}")));
                            *error.status_mut() = status.try_into().unwrap();
                            Err(error)
                        }
                    }
                };
                if let Ok(socket) = tokio_tungstenite::accept_hdr_async(socket, check).await {
                    let _ = sender.send(socket);
                }
            }
        });
        Self {
            address,
            connections,
            handshakes,
        }
    }

    fn client(&self) -> PublicClient {
        PublicClient::builder("secret")
            .account_id("ACC1")
            .base_url(&self.address)
            .max_retries(0)
            .build()
            .unwrap()
    }

    fn stream(&self) -> LiveUpdates {
        self.client().stream(options()).unwrap()
    }

    async fn connection(&mut self) -> Socket {
        timeout(PATIENCE, self.connections.recv())
            .await
            .expect("nobody connected")
            .unwrap()
    }

    fn tokens(&self) -> Vec<String> {
        let handshakes = self.handshakes.lock().unwrap();
        handshakes.iter().map(|(_, token)| token.clone()).collect()
    }
}

async fn sign_in(socket: &mut TcpStream, refusal: Option<u16>, number: usize) {
    let mut buffer = [0; 4096];
    let _ = socket.read(&mut buffer).await.unwrap();
    let body = json!({ "accessToken": format!("token-{number}") }).to_string();
    let status = refusal.unwrap_or(200);
    let answer = format!(
        "HTTP/1.1 {status} X\r\nconnection: close\r\ncontent-length: {}\r\n\r\n{body}",
        body.len()
    );
    socket.write_all(answer.as_bytes()).await.unwrap();
}

fn options() -> StreamOptions {
    StreamOptions {
        min_reconnect_delay: Duration::from_millis(5),
        max_reconnect_delay: Duration::from_millis(20),
        ..StreamOptions::default()
    }
}

fn order(id: &str, version: i64) -> Value {
    json!({
        "orderId": id, "accountNumber": "ACC1", "version": version, "status": "NEW",
        "instrument": { "symbol": "AAPL", "type": "EQUITY" }, "type": "LIMIT", "side": "BUY",
    })
}

fn trade(id: &str, status: &str) -> Value {
    json!({
        "tradeId": id, "accountNumber": "ACC1", "status": status, "side": "BUY",
        "instrument": { "symbol": "AAPL", "type": "EQUITY" }, "quantity": "1", "price": "200.5",
        "timestamp": "2026-12-23T15:00:00Z",
    })
}

fn order_message(order: Value) -> Value {
    json!({ "channel": "order", "type": "ORDER_UPDATE", "data": order, "timestamp": "2026-12-23T15:00:00Z" })
}

fn trade_message(trade: Value) -> Value {
    json!({ "channel": "trade", "type": "TRADE", "data": trade })
}

async fn send(socket: &mut Socket, message: impl ToString) {
    let message = Message::text(message.to_string());
    socket.send(message).await.unwrap();
}

async fn next(updates: &mut LiveUpdates) -> Option<public_rs::Result<LiveUpdate>> {
    timeout(PATIENCE, updates.next())
        .await
        .expect("no update came")
}

/// The next update in a few words.
async fn short(updates: &mut LiveUpdates) -> String {
    match next(updates).await {
        None => "end".to_owned(),
        Some(Err(error)) => format!("error {error}"),
        Some(Ok(update)) => match update {
            LiveUpdate::Connected { is_reconnect, .. } => format!("connected {is_reconnect}"),
            LiveUpdate::Disconnected { reconnect_in, .. } => {
                format!("disconnected {}", reconnect_in.is_some())
            }
            LiveUpdate::Order { order, .. } => format!("{} v{}", order.order_id, order.version),
            LiveUpdate::Trade { trade, .. } => format!("{} {}", trade.trade_id, trade.status),
            LiveUpdate::Unreadable { .. } => "unreadable".to_owned(),
            other => format!("{other:?}"),
        },
    }
}

async fn expect(updates: &mut LiveUpdates, expected: &[&str]) {
    for expected in expected {
        assert_eq!(short(updates).await, *expected);
    }
}

#[tokio::test]
async fn reads_new_and_old_messages_and_ignores_the_rest() {
    let mut server = Server::start(Script::default()).await;
    let mut updates = server.stream();
    let mut socket = server.connection().await;
    expect(&mut updates, &["connected false"]).await;
    assert!(updates.is_connected() && updates.is_running());

    send(&mut socket, order_message(order("new", 1))).await;
    send(&mut socket, json!({ "type": "PONG" })).await;
    send(&mut socket, "not json").await;
    send(&mut socket, json!({ "channel": "news", "type": "HELLO" })).await;
    let old_order = json!({ "channel": "order", "type": "ORDER_UPDATE", "payload": { "order": order("old", 1) } });
    send(&mut socket, old_order).await;
    let old_trade =
        json!({ "channel": "trade", "type": "TRADE", "payload": trade("t-old", "NEW") });
    send(&mut socket, old_trade).await;
    send(&mut socket, order_message(json!({ "orderId": "broken" }))).await;
    send(&mut socket, trade_message(trade("t-new", "NEW"))).await;
    expect(
        &mut updates,
        &["new v1", "old v1", "t-old NEW", "unreadable", "t-new NEW"],
    )
    .await;

    let (address, token) = server.handshakes.lock().unwrap()[0].clone();
    assert_eq!(
        address,
        "/userapigateway?accountIds=ACC1&channels=order,trade"
    );
    assert_eq!(token, "Bearer token-1");
}

/// Sent by Public on 2026-11-17, with the account number replaced. Copied from
/// the Python SDK's tests.
#[tokio::test]
async fn reads_messages_captured_from_public() {
    let mut server = Server::start(Script::default()).await;
    let mut updates = server.stream();
    let mut socket = server.connection().await;
    for message in include_str!("../fixtures/real_live_messages.jsonl").lines() {
        send(&mut socket, message).await;
    }
    expect(
        &mut updates,
        &["connected false", "01a1ea6e-b273-72b6-b78b-a3464afc2b4e v1"],
    )
    .await;

    let Some(Ok(LiveUpdate::Order { order, sent_at })) = next(&mut updates).await else {
        panic!("expected the filled order");
    };
    assert_eq!(order.status, OrderStatus::Filled);
    assert_eq!(order.version, 2);
    assert_eq!(order.filled_quantity, Some(dec!(1)));
    assert_eq!(order.average_price, Some(dec!(150.105)));
    assert!(sent_at.is_some());

    let Some(Ok(LiveUpdate::Trade { trade, .. })) = next(&mut updates).await else {
        panic!("expected the trade");
    };
    assert_eq!(trade.trade_id, "a1222369541");
    assert_eq!(trade.order_id.as_deref(), Some(order.order_id.as_str()));
    assert_eq!(trade.price, dec!(150.105));
    assert_eq!(trade.market_identification_code.as_deref(), Some("JNST"));
}

#[tokio::test]
async fn reconnects_and_still_drops_repeats() {
    let mut server = Server::start(Script::default()).await;
    let mut updates = server.stream();
    let mut first = server.connection().await;
    send(&mut first, order_message(order("a", 2))).await;
    send(&mut first, order_message(order("a", 2))).await;
    send(&mut first, order_message(order("a", 1))).await;
    send(&mut first, trade_message(trade("t", "NEW"))).await;
    send(&mut first, trade_message(trade("t", "NEW"))).await;
    expect(&mut updates, &["connected false", "a v2", "t NEW"]).await;
    drop(first);

    let mut second = server.connection().await;
    send(&mut second, order_message(order("a", 2))).await;
    send(&mut second, trade_message(trade("t", "NEW"))).await;
    send(&mut second, trade_message(trade("t", "CANCELLED"))).await;
    send(&mut second, order_message(order("a", 3))).await;
    expect(
        &mut updates,
        &["disconnected true", "connected true", "t CANCELLED", "a v3"],
    )
    .await;
}

#[tokio::test]
async fn a_hopeless_refusal_stops_it() {
    for status in [400, 403] {
        let server = Server::start(Script::new(&[], &[status])).await;
        let mut updates = server.stream();
        expect(&mut updates, &["disconnected false"]).await;
        let error = next(&mut updates).await.unwrap().unwrap_err();
        assert!(!format!("{error:?}").contains("token-1"), "{error:?}");
        let expected = match status {
            400 => matches!(error, Error::BadRequest(_)),
            _ => matches!(error, Error::Api(_)),
        };
        assert!(expected, "{error:?}");
        expect(&mut updates, &["end"]).await;
        assert_eq!(server.tokens().len(), 1);
    }
}

#[tokio::test]
async fn a_rejected_token_is_replaced_once() {
    let mut server = Server::start(Script::new(&[], &[401])).await;
    let mut updates = server.stream();
    let _socket = server.connection().await;
    expect(&mut updates, &["disconnected true", "connected false"]).await;
    assert_eq!(server.tokens(), ["Bearer token-1", "Bearer token-2"]);

    let server = Server::start(Script::new(&[], &[401, 401])).await;
    let mut updates = server.stream();
    expect(&mut updates, &["disconnected true", "disconnected false"]).await;
    let error = next(&mut updates).await.unwrap().unwrap_err();
    assert!(matches!(error, Error::Unauthorized(_)), "{error:?}");
}

#[tokio::test]
async fn temporary_problems_are_survived() {
    let mut server = Server::start(Script::new(&[503], &[503, 429])).await;
    let mut updates = server.stream();
    let _socket = server.connection().await;
    let expected = ["disconnected true"; 3];
    expect(&mut updates, &expected).await;
    expect(&mut updates, &["connected false"]).await;
}

#[tokio::test]
async fn a_wrong_secret_key_stops_it() {
    let server = Server::start(Script::new(&[401], &[])).await;
    let mut updates = server.stream();
    expect(&mut updates, &["disconnected false"]).await;
    let error = next(&mut updates).await.unwrap().unwrap_err();
    assert!(matches!(error, Error::Unauthorized(_)), "{error:?}");
}

#[tokio::test]
async fn gives_up_after_the_chosen_number_of_tries() {
    let server = Server::start(Script::new(&[], &[503; 9])).await;
    let options = StreamOptions {
        max_reconnects: Some(2),
        ..options()
    };
    let mut updates = server.client().stream(options).unwrap();
    expect(
        &mut updates,
        &[
            "disconnected true",
            "disconnected true",
            "disconnected false",
        ],
    )
    .await;
    let error = next(&mut updates).await.unwrap().unwrap_err();
    assert!(matches!(error, Error::Disconnected(_)), "{error:?}");
    assert_eq!(server.tokens().len(), 3);
}

#[tokio::test]
async fn pings_keep_it_open_and_silence_replaces_it() {
    let mut server = Server::start(Script::default()).await;
    let options = StreamOptions {
        ping_interval: Duration::from_millis(100),
        ..options()
    };
    let mut updates = server.client().stream(options).unwrap();
    let mut socket = server.connection().await;
    expect(&mut updates, &["connected false"]).await;
    for _ in 0..5 {
        let ping = timeout(PATIENCE, socket.next()).await.unwrap().unwrap();
        assert_eq!(ping.unwrap(), Message::text(r#"{"action":"ping"}"#));
        send(&mut socket, json!({ "type": "PONG" })).await;
    }
    assert_eq!(server.tokens().len(), 1, "answered pings keep it open");
    match next(&mut updates).await {
        Some(Ok(LiveUpdate::Disconnected { reason, .. })) => assert!(reason.contains("silent")),
        other => panic!("{other:?}"),
    }
}

async fn was_closed_politely(mut socket: Socket) -> bool {
    timeout(PATIENCE, async {
        while let Some(message) = socket.next().await {
            if matches!(message, Ok(Message::Close(_))) {
                return true;
            }
        }
        false
    })
    .await
    .expect("still open")
}

#[tokio::test]
async fn dropping_or_closing_hangs_up() {
    let mut server = Server::start(Script::default()).await;
    let mut updates = server.stream();
    let socket = server.connection().await;
    expect(&mut updates, &["connected false"]).await;
    drop(updates);
    assert!(was_closed_politely(socket).await);

    let mut updates = server.stream();
    let socket = server.connection().await;
    expect(&mut updates, &["connected false"]).await;
    let watcher = tokio::spawn(was_closed_politely(socket));
    timeout(PATIENCE, updates.close()).await.unwrap();
    assert!(watcher.await.unwrap());
}
