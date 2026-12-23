mod common;

use std::time::{Duration, Instant, SystemTime};

use common::*;
use public_rs::{Error, Instrument, PublicClient};
use serde_json::json;
use wiremock::ResponseTemplate;

fn status(code: u16) -> ResponseTemplate {
    ResponseTemplate::new(code).set_body_json(json!({ "message": "boom", "errorCode": 7004 }))
}

#[tokio::test]
async fn a_temporary_failure_is_retried() {
    for code in [429, 500, 502, 503, 504] {
        let server = signed_in_server().await;
        answer_first(&server, 1, "GET", ACCOUNTS, status(code)).await;
        answer(&server, "GET", ACCOUNTS, no_accounts()).await;
        client(&server).get_accounts().await.unwrap();
        assert_eq!(count(&server, ACCOUNTS).await, 2, "{code}");
    }
}

#[tokio::test]
async fn get_and_post_give_up_the_same_way() {
    let server = signed_in_server().await;
    answer(&server, "GET", ACCOUNTS, status(503)).await;
    answer(&server, "POST", QUOTES, status(503)).await;
    let client = client(&server);

    let get = client.get_accounts().await.unwrap_err();
    let post = client
        .get_quotes(&[Instrument::equity("AAPL")])
        .await
        .unwrap_err();

    for error in [get, post] {
        let Error::Server(error) = error else {
            panic!("{error:?}")
        };
        assert_eq!(
            (error.status, error.message.as_str(), error.code.as_deref()),
            (503, "boom", Some("7004"))
        );
    }
    assert_eq!(count(&server, ACCOUNTS).await, 4);
    assert_eq!(count(&server, QUOTES).await, 4);
}

#[tokio::test]
async fn too_many_requests_reports_the_requested_wait() {
    let server = signed_in_server().await;
    let response = status(429).insert_header("Retry-After", "120");
    answer(&server, "GET", ACCOUNTS, response).await;
    let client = builder(&server).max_retries(0).build().unwrap();
    let error = client.get_accounts().await.unwrap_err();
    assert!(
        matches!(error, Error::RateLimited { retry_after: Some(wait), .. } if wait.as_secs() == 120),
        "{error:?}"
    );
}

async fn time_to_recover(retry_after: &str) -> Duration {
    let server = signed_in_server().await;
    let response = status(429).insert_header("Retry-After", retry_after);
    answer_first(&server, 1, "GET", ACCOUNTS, response).await;
    answer(&server, "GET", ACCOUNTS, no_accounts()).await;
    let started = Instant::now();
    client(&server).get_accounts().await.unwrap();
    started.elapsed()
}

#[tokio::test]
async fn retry_after_is_followed_or_ignored_if_nonsense() {
    let date = httpdate::fmt_http_date(SystemTime::now() + Duration::from_secs(3));
    let (seconds, date, nonsense) = tokio::join!(
        time_to_recover("1"),
        time_to_recover(&date),
        time_to_recover("soon")
    );
    assert!(seconds >= Duration::from_secs(1), "{seconds:?}");
    assert!(date >= Duration::from_secs(1), "{date:?}");
    assert!(nonsense < Duration::from_secs(1), "{nonsense:?}");
}

#[tokio::test]
async fn permanent_failures_are_tried_once() {
    for code in [302, 400, 403, 404] {
        let server = signed_in_server().await;
        let response = status(code).insert_header("Location", "/elsewhere");
        answer(&server, "GET", ACCOUNTS, response).await;
        let error = client(&server).get_accounts().await.unwrap_err();
        let expected = match code {
            400 => matches!(error, Error::BadRequest(_)),
            404 => matches!(error, Error::NotFound(_)),
            _ => matches!(error, Error::Api(_)),
        };
        assert!(expected, "{code}: {error:?}");
        assert_eq!(count(&server, ACCOUNTS).await, 1, "{code}");
        assert_eq!(count(&server, "/elsewhere").await, 0);
    }
}

#[tokio::test]
async fn an_error_page_is_still_readable() {
    let server = signed_in_server().await;
    let page = ResponseTemplate::new(400).set_body_string("<h1>Closed for repairs</h1>");
    answer(&server, "GET", ACCOUNTS, page).await;
    let error = client(&server).get_accounts().await.unwrap_err();
    assert_eq!(
        error.to_string(),
        "bad request: HTTP 400: <h1>Closed for repairs</h1>"
    );
}

#[tokio::test]
async fn an_answer_that_is_not_json_is_a_decode_error() {
    let server = signed_in_server().await;
    let page = ResponseTemplate::new(200).set_body_string("hello");
    answer(&server, "GET", ACCOUNTS, page).await;
    let error = client(&server).get_accounts().await.unwrap_err();
    assert!(matches!(error, Error::Decode(_)), "{error:?}");
}

#[tokio::test]
async fn a_dead_address_is_a_network_error() {
    let client = PublicClient::builder("my-secret-key")
        .base_url("http://127.0.0.1:1")
        .retry_delay(Duration::from_millis(1))
        .build()
        .unwrap();
    let error = client.get_accounts().await.unwrap_err();
    assert!(matches!(error, Error::Network(_)), "{error:?}");
}

#[tokio::test]
async fn a_slow_answer_is_retried_then_reported() {
    let server = signed_in_server().await;
    let slow = no_accounts().set_delay(Duration::from_secs(5));
    answer(&server, "GET", ACCOUNTS, slow).await;
    let client = builder(&server)
        .timeout(Duration::from_millis(200))
        .max_retries(1)
        .build()
        .unwrap();
    let error = client.get_accounts().await.unwrap_err();
    assert!(matches!(error, Error::Network(_)), "{error:?}");
    assert_eq!(count(&server, ACCOUNTS).await, 2);
}
