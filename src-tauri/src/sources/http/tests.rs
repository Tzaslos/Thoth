use std::{
    collections::VecDeque,
    sync::{Arc, Mutex},
    time::Duration,
};

use async_trait::async_trait;
use tokio_util::sync::CancellationToken;

use super::{
    validate_url, CachedHttpClient, HttpRequest, HttpResponse, HttpTransport, SourceError,
};
use crate::db::Database;

#[derive(Default)]
struct QueueTransport {
    queue: Mutex<VecDeque<Result<HttpResponse, SourceError>>>,
    requests: Mutex<Vec<HttpRequest>>,
}

#[async_trait]
impl HttpTransport for QueueTransport {
    async fn send(&self, request: HttpRequest) -> Result<HttpResponse, SourceError> {
        self.requests.lock().unwrap().push(request);
        self.queue
            .lock()
            .unwrap()
            .pop_front()
            .unwrap_or(Err(SourceError::Transport))
    }
}

fn temp_db() -> std::path::PathBuf {
    static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
    let id = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let path = std::env::temp_dir().join(format!("thoth-http-{}-{id}.sqlite3", std::process::id()));
    path
}

async fn make_client(
    responses: Vec<Result<HttpResponse, SourceError>>,
    attempts: u8,
) -> (CachedHttpClient, Arc<QueueTransport>, std::path::PathBuf) {
    let path = temp_db();
    let database = Database::connect(&path).await.unwrap();
    let transport = Arc::new(QueueTransport::default());
    transport.queue.lock().unwrap().extend(responses);
    let client = CachedHttpClient::new(
        database,
        transport.clone(),
        "THOTH/test (+https://github.com/Tzaslos/Thoth)".into(),
        256,
        attempts,
        Duration::ZERO,
    );
    (client, transport, path)
}

fn response(
    status: u16,
    headers: &[(&str, &str)],
    body: &str,
) -> Result<HttpResponse, SourceError> {
    Ok(HttpResponse::new(status, headers, body.as_bytes().to_vec()))
}

fn cleanup(path: std::path::PathBuf) {
    let _ = std::fs::remove_file(&path);
    let _ = std::fs::remove_file(path.with_extension("sqlite3-wal"));
    let _ = std::fs::remove_file(path.with_extension("sqlite3-shm"));
}

#[tokio::test]
async fn sends_etag_and_last_modified_then_reuses_cached_body_after_304() {
    let (client, transport, path) = make_client(
        vec![
            response(
                200,
                &[
                    ("etag", "\"v1\""),
                    ("last-modified", "Wed, 21 Oct 2015 07:28:00 GMT"),
                    ("cache-control", "max-age=0"),
                ],
                r#"{"count":7}"#,
            ),
            response(304, &[("cache-control", "max-age=300")], ""),
        ],
        1,
    )
    .await;
    let url = reqwest::Url::parse("https://poe.ninja/poe2/api/economy/leagues").unwrap();
    let token = CancellationToken::new();

    let (first, first_meta): (serde_json::Value, _) = client
        .get_json("fixture:etag", url.clone(), &token)
        .await
        .unwrap();
    assert_eq!(first["count"], 7);
    assert_eq!(first_meta.http_status, 200);
    assert!(!first_meta.from_cache && !first_meta.not_modified);
    assert_eq!(first_meta.source_observed_at, first_meta.last_checked_at);
    let (second, second_meta): (serde_json::Value, _) = client
        .get_json("fixture:etag", url.clone(), &token)
        .await
        .unwrap();
    assert_eq!(second, first);
    assert!(second_meta.not_modified);
    assert_eq!(
        second_meta.source_observed_at,
        first_meta.source_observed_at
    );
    assert!(second_meta.last_checked_at >= second_meta.source_observed_at);
    let (third, third_meta): (serde_json::Value, _) =
        client.get_json("fixture:etag", url, &token).await.unwrap();
    assert_eq!(third, first);
    assert!(third_meta.from_cache);
    assert_eq!(third_meta.source_observed_at, first_meta.source_observed_at);
    assert!(third_meta.last_checked_at >= second_meta.last_checked_at);

    let requests = transport.requests.lock().unwrap();
    assert_eq!(requests.len(), 2);
    assert!(requests[1]
        .headers
        .contains(&("If-None-Match".into(), "\"v1\"".into())));
    assert!(requests[1].headers.contains(&(
        "If-Modified-Since".into(),
        "Wed, 21 Oct 2015 07:28:00 GMT".into()
    )));
    drop(requests);
    drop(client);
    cleanup(path);
}

#[tokio::test]
async fn retries_rate_limit_and_server_errors_with_bounded_attempts() {
    let (client, transport, path) = make_client(
        vec![
            response(429, &[("retry-after", "0")], "busy"),
            response(500, &[], "server error"),
            response(200, &[("cache-control", "max-age=300")], r#"{"ok":true}"#),
        ],
        3,
    )
    .await;
    let url = reqwest::Url::parse("https://poe.ninja/poe2/api/economy/leagues").unwrap();
    let result: serde_json::Value = client
        .get_json("retry", url, &CancellationToken::new())
        .await
        .unwrap()
        .0;
    assert_eq!(result["ok"], true);
    assert_eq!(transport.requests.lock().unwrap().len(), 3);
    drop(client);
    cleanup(path);
}

#[tokio::test]
async fn does_not_retry_not_found_or_unbounded_timeout_and_rejects_oversized_bodies() {
    let (client, transport, path) = make_client(vec![response(404, &[], "missing")], 3).await;
    let url = reqwest::Url::parse("https://poe.ninja/poe2/api/economy/leagues").unwrap();
    assert!(matches!(
        client
            .get_json::<serde_json::Value>("404", url, &CancellationToken::new())
            .await,
        Err(crate::error::AppError::Source(SourceError::HttpStatus(404)))
    ));
    assert_eq!(transport.requests.lock().unwrap().len(), 1);
    drop(client);
    cleanup(path);

    let (client, transport, path) = make_client(
        vec![Err(SourceError::Timeout), Err(SourceError::Timeout)],
        2,
    )
    .await;
    let url = reqwest::Url::parse("https://poe.ninja/poe2/api/economy/leagues").unwrap();
    assert!(matches!(
        client
            .get_json::<serde_json::Value>("timeout", url, &CancellationToken::new())
            .await,
        Err(crate::error::AppError::Source(SourceError::Timeout))
    ));
    assert_eq!(transport.requests.lock().unwrap().len(), 2);
    drop(client);
    cleanup(path);

    let (client, _, path) = make_client(vec![response(200, &[], &"x".repeat(300))], 1).await;
    let url = reqwest::Url::parse("https://poe.ninja/poe2/api/economy/leagues").unwrap();
    assert!(matches!(
        client
            .get_json::<serde_json::Value>("large", url, &CancellationToken::new())
            .await,
        Err(crate::error::AppError::Source(
            SourceError::ResponseTooLarge
        ))
    ));
    drop(client);
    cleanup(path);
}

#[tokio::test]
async fn rejects_unapproved_url_schemes_and_hosts() {
    assert!(validate_url(
        &reqwest::Url::parse("https://poe.ninja/poe2/api/economy/leagues").unwrap()
    )
    .is_ok());
    assert!(matches!(
        validate_url(&reqwest::Url::parse("http://poe.ninja/poe2/api/economy/leagues").unwrap()),
        Err(SourceError::UnapprovedHost)
    ));
    assert!(matches!(
        validate_url(&reqwest::Url::parse("https://example.com/").unwrap()),
        Err(SourceError::UnapprovedHost)
    ));
    assert!(matches!(
        validate_url(&reqwest::Url::parse("https://poe.ninja:444/").unwrap()),
        Err(SourceError::UnapprovedHost)
    ));
}

#[test]
fn restricts_market_endpoint_paths_and_dns_addresses() {
    assert!(validate_url(&reqwest::Url::parse("https://poe.ninja/poe2/api/economy/exchange/current/overview?league=Standard&type=Currency").unwrap()).is_ok());
    assert!(matches!(
        validate_url(
            &reqwest::Url::parse("https://poe.ninja/poe2/api/economy/other?url=http://localhost")
                .unwrap()
        ),
        Err(SourceError::UnapprovedHost)
    ));
    assert!(!super::is_public_address("127.0.0.1".parse().unwrap()));
    assert!(!super::is_public_address("10.0.0.1".parse().unwrap()));
    assert!(!super::is_public_address("::1".parse().unwrap()));
    assert!(super::is_public_address("8.8.8.8".parse().unwrap()));
}

#[tokio::test]
async fn cancellation_prevents_request_dispatch() {
    let (client, transport, path) =
        make_client(vec![response(200, &[], r#"{"ok":true}"#)], 1).await;
    let token = CancellationToken::new();
    token.cancel();
    let url = reqwest::Url::parse("https://poe.ninja/poe2/api/economy/leagues").unwrap();
    assert!(matches!(
        client
            .get_json::<serde_json::Value>("cancel", url, &token)
            .await,
        Err(crate::error::AppError::Source(SourceError::Cancelled))
    ));
    assert!(transport.requests.lock().unwrap().is_empty());
    drop(client);
    cleanup(path);
}

#[test]
fn parses_retry_after_as_seconds_or_bounded_http_date() {
    assert_eq!(
        super::parse_retry_after("10"),
        Some(Duration::from_secs(10))
    );
    assert_eq!(
        super::parse_retry_after("100"),
        Some(Duration::from_secs(30))
    );
    assert!(super::parse_retry_after("not a date").is_none());
}
