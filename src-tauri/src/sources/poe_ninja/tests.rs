use std::{
    sync::{Arc, Mutex},
    time::Duration,
};

use async_trait::async_trait;
use tokio_util::sync::CancellationToken;

use super::{normalize_overview, MarketSource, OverviewDto, PoeNinjaSource, PoeNinjaSourceConfig};
use crate::{
    db::Database,
    sources::{HttpRequest, HttpResponse, HttpTransport, MarketCategory, SourceError},
};

#[derive(Default)]
struct FixtureTransport {
    response: Mutex<Vec<HttpResponse>>,
    requests: Mutex<Vec<HttpRequest>>,
}

#[async_trait]
impl HttpTransport for FixtureTransport {
    async fn send(&self, request: HttpRequest) -> Result<HttpResponse, SourceError> {
        self.requests.lock().unwrap().push(request);
        let mut responses = self.response.lock().unwrap();
        if responses.is_empty() {
            return Err(SourceError::Transport);
        }
        Ok(responses.remove(0))
    }
}

async fn fixture_source(
    body: &str,
    status: u16,
) -> (PoeNinjaSource, Arc<FixtureTransport>, std::path::PathBuf) {
    static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
    let id = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let path =
        std::env::temp_dir().join(format!("thoth-source-{}-{id}.sqlite3", std::process::id()));
    let database = Database::connect(&path).await.unwrap();
    let transport = Arc::new(FixtureTransport::default());
    transport.response.lock().unwrap().push(HttpResponse::new(
        status,
        &[("cache-control", "max-age=300")],
        body.as_bytes().to_vec(),
    ));
    let source = PoeNinjaSource::with_transport(
        database,
        PoeNinjaSourceConfig {
            timeout: Duration::from_secs(5),
            retry_max_attempts: 1,
            retry_base_delay: Duration::ZERO,
            contact: None,
        },
        transport.clone(),
        "THOTH/test (+https://github.com/Tzaslos/Thoth)".into(),
    );
    (source, transport, path)
}

fn cleanup(path: std::path::PathBuf) {
    let _ = std::fs::remove_file(&path);
    let _ = std::fs::remove_file(path.with_extension("sqlite3-wal"));
    let _ = std::fs::remove_file(path.with_extension("sqlite3-shm"));
}

fn category(api: &str, collection_type: &str) -> MarketCategory {
    MarketCategory {
        id: if collection_type == "exchange" {
            "currency"
        } else {
            "unique_weapons"
        }
        .into(),
        display_name: api.into(),
        api_category: api.into(),
        collection_type: collection_type.into(),
        enabled: true,
    }
}

#[tokio::test]
async fn parses_valid_and_empty_league_lists_and_ignores_unknown_fields() {
    let (source, _, path) = fixture_source(
        r#"[
      {"id":"Conquerors of Wraeclast","name":"Conquerors of Wraeclast","extra":"ignored"},
      {"id":"Standard","name":"Standard"}
    ]"#,
        200,
    )
    .await;
    let (leagues, _) = source
        .fetch_leagues(&CancellationToken::new())
        .await
        .unwrap();
    assert_eq!(leagues.len(), 2);
    assert_eq!(leagues[0].id, "Conquerors of Wraeclast");
    assert!(leagues.iter().all(|league| league.active));
    drop(source);
    cleanup(path);

    let (source, _, path) = fixture_source("[]", 200).await;
    assert!(source
        .fetch_leagues(&CancellationToken::new())
        .await
        .unwrap()
        .0
        .is_empty());
    drop(source);
    cleanup(path);
}

#[test]
fn normalizes_exchange_rates_separately_from_primary_valuations() {
    let response: OverviewDto = serde_json::from_str(
        r#"{
      "core": {
        "primary":"divine", "secondary":"chaos",
        "rates":{"chaos":28.68,"exalted":202.9},
        "items":[{"id":"divine","name":"Divine Orb"},{"id":"chaos","name":"Chaos Orb"}]
      },
      "lines":[{
        "id":"chaos","primaryValue":0.0349,"volumePrimaryValue":189.4,
        "maxVolumeCurrency":"divine","maxVolumeRate":0.0349,
        "sparkline":{"totalChange":2.5,"data":[0,1,2]}
      }]
    }"#,
    )
    .unwrap();
    let normalized = normalize_overview(response, &category("Currency", "exchange")).unwrap();
    assert_eq!(normalized.observations.len(), 1);
    assert_eq!(normalized.currency_rates.len(), 1);
    assert_eq!(normalized.reference_currency.as_deref(), Some("divine"));
    let observation = &normalized.observations[0];
    let rate = &normalized.currency_rates[0];
    assert_eq!(observation.primary_value, 0.0349);
    assert_eq!(observation.reference_currency.as_deref(), Some("divine"));
    assert_eq!(rate.currency_name, "Chaos Orb");
    assert_eq!(rate.exchange_rate, Some(28.68));
    assert_eq!(rate.primary_value, 0.0349);
    assert_eq!(rate.volume_primary_value, Some(189.4));
    assert_eq!(rate.secondary_reference_currency.as_deref(), Some("chaos"));
    assert!(observation.metadata_json.is_none());
}

#[test]
fn accepts_stash_lines_with_missing_optional_fields_and_ignores_unknown_fields() {
    let response: OverviewDto = serde_json::from_str(
        r#"{
      "lines":[{
        "id":729,"itemId":"Runeseeker's Call Runemastered Runic Fork",
        "detailsId":"runeseekers-call","name":"Runeseeker's Call",
        "baseType":"Runic Fork","primaryValue":114.5,"listingCount":6,
        "unrecognizedFromFutureApi":{"flag":true}
      }]
    }"#,
    )
    .unwrap();
    let normalized = normalize_overview(response, &category("UniqueWeapons", "stash")).unwrap();
    let item = &normalized.observations[0];
    assert_eq!(
        item.item_id,
        "stash:UniqueWeapons:Runeseeker's Call Runemastered Runic Fork"
    );
    assert_eq!(item.name, "Runeseeker's Call");
    assert_eq!(item.base_type.as_deref(), Some("Runic Fork"));
    assert_eq!(item.primary_value, 114.5);
    assert_eq!(item.listing_count, Some(6));
    assert!(item.metadata_json.is_none());

    let with_modifiers: OverviewDto = serde_json::from_str(
        r#"{
      "lines":[{"id":1,"itemId":"stable-item","name":"Unique","primaryValue":1,
        "explicitModifiers":[{"text":"+10 to maximum Life"}],"corrupted":false,
        "sparkLine":{"data":[1.0,1.2]},"flavourText":"A fixture quote."}]
    }"#,
    )
    .unwrap();
    let normalized =
        normalize_overview(with_modifiers, &category("UniqueWeapons", "stash")).unwrap();
    let metadata: serde_json::Value =
        serde_json::from_str(normalized.observations[0].metadata_json.as_ref().unwrap()).unwrap();
    assert_eq!(
        metadata["explicitModifiers"][0]["text"],
        "+10 to maximum Life"
    );
    assert_eq!(metadata["corrupted"], false);
    assert_eq!(metadata["sparkLine"]["data"][1], 1.2);
    assert_eq!(metadata["flavourText"], "A fixture quote.");
}

#[tokio::test]
async fn malformed_json_missing_required_values_and_http_errors_are_controlled() {
    let (source, _, path) = fixture_source("{broken", 200).await;
    assert!(matches!(
        source.fetch_leagues(&CancellationToken::new()).await,
        Err(SourceError::InvalidJson)
    ));
    drop(source);
    cleanup(path);

    let response: OverviewDto =
        serde_json::from_str(r#"{"lines":[{"id":"x","name":"No price"}]}"#).unwrap();
    assert!(matches!(
        normalize_overview(response, &category("UniqueWeapons", "stash")),
        Err(SourceError::InvalidPayload(_))
    ));

    let (source, _, path) = fixture_source("not found", 404).await;
    assert!(matches!(
        source.fetch_leagues(&CancellationToken::new()).await,
        Err(SourceError::HttpStatus(404))
    ));
    drop(source);
    cleanup(path);
}
