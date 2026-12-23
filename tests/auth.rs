mod common;

use std::time::Duration;

use common::*;
use public_rs::Error;
use serde_json::json;
use wiremock::matchers::{body_json, header, method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

#[tokio::test]
async fn sign_in_sends_the_key_and_requests_send_the_token() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path(SIGN_IN))
        .and(body_json(
            json!({ "secret": "my-secret-key", "validityInMinutes": 15 }),
        ))
        .respond_with(ok(json!({ "accessToken": "token-1" })))
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path(ACCOUNTS))
        .and(header("Authorization", "Bearer token-1"))
        .respond_with(no_accounts())
        .mount(&server)
        .await;
    client(&server).get_accounts().await.unwrap();
}

#[tokio::test]
async fn a_five_minute_token_is_reused() {
    let server = signed_in_server().await;
    answer(&server, "GET", ACCOUNTS, no_accounts()).await;
    let client = builder(&server).token_minutes(5).build().unwrap();
    for _ in 0..5 {
        client.get_accounts().await.unwrap();
    }
    assert_eq!(count(&server, SIGN_IN).await, 1);
}

#[tokio::test]
async fn simultaneous_requests_and_accounts_share_one_sign_in() {
    let server = MockServer::start().await;
    let slow = ok(json!({ "accessToken": "token-1" })).set_delay(Duration::from_millis(100));
    answer(&server, "POST", SIGN_IN, slow).await;
    answer(&server, "GET", ACCOUNTS, no_accounts()).await;
    let client = client(&server);
    let requests: Vec<_> = (0..20)
        .map(|n| {
            let client = client.with_account(format!("ACC{n}"));
            tokio::spawn(async move { client.get_accounts().await })
        })
        .collect();
    for request in requests {
        request.await.unwrap().unwrap();
    }
    assert_eq!(count(&server, SIGN_IN).await, 1);
    assert_eq!(count(&server, ACCOUNTS).await, 20);
}

#[tokio::test]
async fn a_rejected_token_is_replaced_once() {
    let server = MockServer::start().await;
    let first = ok(json!({ "accessToken": "token-1" }));
    answer_first(&server, 1, "POST", SIGN_IN, first).await;
    let second = ok(json!({ "accessToken": "token-2" }));
    answer(&server, "POST", SIGN_IN, second).await;
    Mock::given(header("Authorization", "Bearer token-1"))
        .respond_with(ResponseTemplate::new(401))
        .mount(&server)
        .await;
    Mock::given(header("Authorization", "Bearer token-2"))
        .respond_with(no_accounts())
        .mount(&server)
        .await;
    client(&server).get_accounts().await.unwrap();
    assert_eq!(count(&server, SIGN_IN).await, 2);
    assert_eq!(count(&server, ACCOUNTS).await, 2);
}

#[tokio::test]
async fn a_second_rejection_is_reported_without_the_token() {
    let server = signed_in_server().await;
    let rejection =
        ResponseTemplate::new(401).set_body_json(json!({ "message": "bad token token-1" }));
    answer(&server, "GET", ACCOUNTS, rejection).await;
    let error = client(&server).get_accounts().await.unwrap_err();
    assert!(matches!(error, Error::Unauthorized(_)), "{error:?}");
    assert!(!format!("{error} {error:?}").contains("token-1"));
    assert_eq!(count(&server, SIGN_IN).await, 2);
    assert_eq!(count(&server, ACCOUNTS).await, 2);
}

#[tokio::test]
async fn a_rejected_key_fails_at_once_without_showing_the_key() {
    let server = MockServer::start().await;
    let rejection =
        ResponseTemplate::new(401).set_body_json(json!({ "message": "bad key my-secret-key" }));
    answer(&server, "POST", SIGN_IN, rejection).await;
    let client = client(&server);
    let error = client.get_accounts().await.unwrap_err();
    assert!(matches!(error, Error::Unauthorized(_)), "{error:?}");
    let shown = format!("{error} {error:?} {client:?} {:?}", builder(&server));
    assert!(!shown.contains("my-secret-key"), "{shown}");
    assert_eq!(count(&server, SIGN_IN).await, 1);
}

#[tokio::test]
async fn a_sign_in_without_a_token_is_an_error() {
    for body in [
        json!({}),
        json!({ "accessToken": null }),
        json!({ "accessToken": "" }),
    ] {
        let server = MockServer::start().await;
        answer(&server, "POST", SIGN_IN, ok(body)).await;
        let error = client(&server).get_accounts().await.unwrap_err();
        assert!(matches!(error, Error::Decode(_)), "{error:?}");
    }
}
