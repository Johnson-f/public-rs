#![allow(dead_code, reason = "each test file uses a different part")]

use std::time::Duration;

use public_rs::{PublicClient, PublicClientBuilder};
use serde_json::{Value, json};
use wiremock::matchers::{method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

pub const SIGN_IN: &str = "/userapiauthservice/personal/access-tokens";
pub const ACCOUNTS: &str = "/userapigateway/trading/account";
pub const PORTFOLIO: &str = "/userapigateway/trading/ACC1/portfolio/v2";
pub const QUOTES: &str = "/userapigateway/marketdata/ACC1/quotes";

pub async fn signed_in_server() -> MockServer {
    let server = MockServer::start().await;
    answer(
        &server,
        "POST",
        SIGN_IN,
        ok(json!({ "accessToken": "token-1" })),
    )
    .await;
    server
}

pub fn builder(server: &MockServer) -> PublicClientBuilder {
    PublicClient::builder("my-secret-key")
        .account_id("ACC1")
        .base_url(server.uri())
        .retry_delay(Duration::from_millis(1))
}

pub fn client(server: &MockServer) -> PublicClient {
    builder(server).build().unwrap()
}

pub fn ok(body: Value) -> ResponseTemplate {
    ResponseTemplate::new(200).set_body_json(body)
}

pub fn no_accounts() -> ResponseTemplate {
    ok(json!({ "accounts": [] }))
}

pub async fn answer(server: &MockServer, verb: &str, at: &str, response: ResponseTemplate) {
    Mock::given(method(verb))
        .and(path(at))
        .respond_with(response)
        .mount(server)
        .await;
}

pub async fn answer_first(
    server: &MockServer,
    times: u64,
    verb: &str,
    at: &str,
    response: ResponseTemplate,
) {
    Mock::given(method(verb))
        .and(path(at))
        .respond_with(response)
        .up_to_n_times(times)
        .with_priority(1)
        .mount(server)
        .await;
}

pub async fn count(server: &MockServer, at: &str) -> usize {
    let requests = server.received_requests().await.unwrap();
    requests.iter().filter(|r| r.url.path() == at).count()
}
