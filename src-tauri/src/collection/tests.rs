use std::{
    collections::HashSet,
    sync::{
        atomic::{AtomicUsize, Ordering},
        Arc, Mutex,
    },
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use async_trait::async_trait;
use tokio::time::sleep;
use tokio_util::sync::CancellationToken;

use super::{CollectionRequest, CollectionService};
use crate::{
    db::Database,
    sources::{
        CurrencyRateObservation, League, MarketCategory, MarketObservation, MarketOverview,
        MarketSource, SourceError, SourceFetchMetadata,
    },
};

#[derive(Clone)]
struct MockSource {
    leagues: Arc<Mutex<Vec<League>>>,
    failures: Arc<Mutex<HashSet<String>>>,
    unavailable: Arc<Mutex<HashSet<String>>>,
    delay: Duration,
    active: Arc<AtomicUsize>,
    max_active: Arc<AtomicUsize>,
    overview_calls: Arc<AtomicUsize>,
    fetch_sequence: Arc<AtomicUsize>,
}

impl MockSource {
    fn new(leagues: Vec<League>) -> Self {
        Self {
            leagues: Arc::new(Mutex::new(leagues)),
            failures: Arc::new(Mutex::new(HashSet::new())),
            unavailable: Arc::new(Mutex::new(HashSet::new())),
            delay: Duration::ZERO,
            active: Arc::new(AtomicUsize::new(0)),
            max_active: Arc::new(AtomicUsize::new(0)),
            overview_calls: Arc::new(AtomicUsize::new(0)),
            fetch_sequence: Arc::new(AtomicUsize::new(0)),
        }
    }

    fn current_leagues(&self) -> Vec<League> {
        self.leagues.lock().unwrap().clone()
    }
    fn set_leagues(&self, leagues: Vec<League>) {
        *self.leagues.lock().unwrap() = leagues;
    }
    fn enable_failure(&self, category: &str) {
        self.failures.lock().unwrap().insert(category.into());
    }
    fn enable_unavailable(&self, category: &str) {
        self.unavailable.lock().unwrap().insert(category.into());
    }
}

struct ActiveGuard(Arc<AtomicUsize>);
impl Drop for ActiveGuard {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::SeqCst);
    }
}

#[async_trait]
impl MarketSource for MockSource {
    async fn fetch_leagues(
        &self,
        cancellation: &CancellationToken,
    ) -> Result<(Vec<League>, SourceFetchMetadata), SourceError> {
        if cancellation.is_cancelled() {
            return Err(SourceError::Cancelled);
        }
        Ok((
            self.current_leagues(),
            SourceFetchMetadata {
                http_status: 200,
                from_cache: false,
                not_modified: false,
                source_observed_at: 1_700_000_000,
                last_checked_at: 1_700_000_000,
            },
        ))
    }

    async fn fetch_overview(
        &self,
        _league: &League,
        category: &MarketCategory,
        cancellation: &CancellationToken,
    ) -> Result<(MarketOverview, SourceFetchMetadata), SourceError> {
        self.overview_calls.fetch_add(1, Ordering::SeqCst);
        if self.unavailable.lock().unwrap().contains(&category.id) {
            return Err(SourceError::HttpStatus(404));
        }
        if self.failures.lock().unwrap().contains(&category.id) {
            return Err(SourceError::Timeout);
        }
        let current = self.active.fetch_add(1, Ordering::SeqCst) + 1;
        self.max_active.fetch_max(current, Ordering::SeqCst);
        let _guard = ActiveGuard(self.active.clone());
        if !self.delay.is_zero() {
            tokio::select! {
                _ = cancellation.cancelled() => return Err(SourceError::Cancelled),
                _ = sleep(self.delay) => {},
            }
        }
        let is_exchange = category.collection_type == "exchange";
        let item_id = if is_exchange {
            format!("exchange:{}:chaos", category.api_category)
        } else {
            format!("stash:{}:item-1", category.api_category)
        };
        let value = if is_exchange { 0.0349 } else { 114.5 };
        let observation = MarketObservation {
            item_id: item_id.clone(),
            name: if is_exchange {
                "Chaos Orb".into()
            } else {
                "Unique Test Item".into()
            },
            base_type: (!is_exchange).then(|| "Runic Fork".into()),
            category_id: category.id.clone(),
            details_id: Some("test-item".into()),
            primary_value: value,
            reference_currency: is_exchange.then(|| "divine".into()),
            listing_count: (!is_exchange).then_some(6),
            metadata_json: None,
        };
        let currency_rates = if is_exchange {
            vec![CurrencyRateObservation {
                item_id,
                category_id: category.id.clone(),
                currency_id: "chaos".into(),
                currency_name: "Chaos Orb".into(),
                reference_currency: "divine".into(),
                secondary_reference_currency: Some("chaos".into()),
                exchange_rate: Some(28.68),
                primary_value: value,
                volume_primary_value: Some(189.4),
                max_volume_currency: Some("divine".into()),
                max_volume_rate: Some(0.0349),
            }]
        } else {
            Vec::new()
        };
        let retrieved_at = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_secs() as i64
            + self.fetch_sequence.fetch_add(1, Ordering::SeqCst) as i64;
        Ok((
            MarketOverview {
                observations: vec![observation],
                currency_rates,
                reference_currency: is_exchange.then(|| "divine".into()),
                retrieved_at,
            },
            SourceFetchMetadata {
                http_status: 200,
                from_cache: false,
                not_modified: false,
                source_observed_at: retrieved_at,
                last_checked_at: retrieved_at,
            },
        ))
    }
}

fn league(id: &str) -> League {
    League {
        id: id.into(),
        name: id.into(),
        active: true,
    }
}

fn path(test: &str) -> std::path::PathBuf {
    static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
    let id = NEXT.fetch_add(1, Ordering::Relaxed);
    std::env::temp_dir().join(format!(
        "thoth-collect-{test}-{}-{id}.sqlite3",
        std::process::id()
    ))
}

fn cleanup(path: std::path::PathBuf) {
    let _ = std::fs::remove_file(&path);
    let _ = std::fs::remove_file(path.with_extension("sqlite3-wal"));
    let _ = std::fs::remove_file(path.with_extension("sqlite3-shm"));
}

async fn disable_except(database: &Database, category_ids: &[&str]) {
    for category in database.market_categories(false).await.unwrap() {
        if !category_ids.contains(&category.id.as_str()) {
            database
                .set_category_enabled(&category.id, false)
                .await
                .unwrap();
        }
    }
}

fn service(database: &Database, source: MockSource) -> CollectionService {
    CollectionService::new(database.clone(), Arc::new(source))
}

#[tokio::test]
async fn repeated_exchange_collection_updates_current_rates_without_duplicates() {
    let db_path = path("exchange");
    let database = Database::connect(&db_path).await.unwrap();
    let source = MockSource::new(vec![league("League One")]);
    let collector = service(&database, source);
    let request = CollectionRequest {
        league_id: None,
        category_id: Some("currency".into()),
        category_ids: None,
        security_context: None,
    };

    let first = collector
        .collect_once(request.clone(), &CancellationToken::new())
        .await
        .unwrap();
    let second = collector
        .collect_once(request, &CancellationToken::new())
        .await
        .unwrap();
    assert_eq!(first.records_retrieved, 1);
    assert_eq!(second.records_stored, 1);
    assert_eq!(database.currency_rate_count().await.unwrap(), 1);
    assert_eq!(database.currency_snapshot_count().await.unwrap(), 2);
    assert_eq!(database.price_snapshot_count().await.unwrap(), 0);
    assert_eq!(database.current_market_items_count().await.unwrap(), 1);
    assert_eq!(database.current_price_count().await.unwrap(), 0);
    let status = database.collection_status().await.unwrap();
    assert_eq!(status.jobs.len(), 2);
    assert!(status.jobs.iter().all(|job| job.status == "completed"));
    assert_eq!(status.source.health_status, "healthy");
    drop(collector);
    drop(database);
    cleanup(db_path);
}

#[tokio::test]
async fn stash_prices_store_listings_and_survive_restart() {
    let db_path = path("stash");
    let database = Database::connect(&db_path).await.unwrap();
    let source = MockSource::new(vec![league("League One")]);
    let collector = service(&database, source.clone());
    let request = CollectionRequest {
        league_id: None,
        category_id: Some("unique_weapons".into()),
        category_ids: None,
        security_context: None,
    };
    collector
        .collect_once(request.clone(), &CancellationToken::new())
        .await
        .unwrap();
    let item_id = "stash:UniqueWeapons:item-1";
    assert_eq!(
        database.current_price(item_id, "League One").await.unwrap(),
        Some((114.5, Some(6)))
    );
    drop(collector);
    drop(database);

    let reopened = Database::connect(&db_path).await.unwrap();
    assert_eq!(reopened.current_price_count().await.unwrap(), 1);
    assert_eq!(reopened.price_snapshot_count().await.unwrap(), 1);
    let collector = service(&reopened, source);
    collector
        .collect_once(request, &CancellationToken::new())
        .await
        .unwrap();
    assert_eq!(reopened.current_price_count().await.unwrap(), 1);
    assert_eq!(reopened.price_snapshot_count().await.unwrap(), 2);
    drop(collector);
    drop(reopened);
    cleanup(db_path);
}

#[tokio::test]
async fn cached_and_not_modified_payloads_keep_the_original_observation_time_without_snapshots() {
    let db_path = path("snapshot-timestamps");
    let database = Database::connect(&db_path).await.unwrap();
    let league = league("League One");
    database
        .discover_leagues(std::slice::from_ref(&league))
        .await
        .unwrap();
    let category = database
        .market_categories(false)
        .await
        .unwrap()
        .into_iter()
        .find(|item| item.id == "unique_weapons")
        .unwrap();
    let source_time = 1_700_000_000;
    let checked_later = source_time + 300;
    let make_overview = |value, retrieved_at| MarketOverview {
        observations: vec![MarketObservation {
            item_id: "stash:UniqueWeapons:timestamp-test".into(),
            name: "Timestamp Test Item".into(),
            base_type: Some("Test Sword".into()),
            category_id: category.id.clone(),
            details_id: None,
            primary_value: value,
            reference_currency: None,
            listing_count: Some(2),
            metadata_json: None,
        }],
        currency_rates: Vec::new(),
        reference_currency: None,
        retrieved_at,
    };
    let first_job = database.start_job(Some(&league.id)).await.unwrap().unwrap();
    database
        .persist_overview(
            first_job,
            &league,
            &category,
            &make_overview(10.0, source_time),
            SourceFetchMetadata {
                http_status: 200,
                from_cache: false,
                not_modified: false,
                source_observed_at: source_time,
                last_checked_at: source_time,
            },
        )
        .await
        .unwrap();
    database
        .finish_job(first_job, "completed", 1, 1, None)
        .await
        .unwrap();
    assert_eq!(database.price_snapshot_count().await.unwrap(), 1);

    let cache_job = database.start_job(Some(&league.id)).await.unwrap().unwrap();
    database
        .persist_overview(
            cache_job,
            &league,
            &category,
            &make_overview(10.0, checked_later),
            SourceFetchMetadata {
                http_status: 200,
                from_cache: true,
                not_modified: false,
                source_observed_at: source_time,
                last_checked_at: checked_later,
            },
        )
        .await
        .unwrap();
    database
        .finish_job(cache_job, "completed", 1, 1, None)
        .await
        .unwrap();
    assert_eq!(
        database
            .current_price_observed_at("stash:UniqueWeapons:timestamp-test", &league.id)
            .await
            .unwrap()
            .as_deref(),
        Some("2023-11-14T22:13:20.000Z")
    );
    assert_eq!(database.price_snapshot_count().await.unwrap(), 1);

    let new_time = source_time + 600;
    let fresh_job = database.start_job(Some(&league.id)).await.unwrap().unwrap();
    let mut fresh_overview = make_overview(10.0, new_time);
    fresh_overview.retrieved_at = new_time;
    let mut metadata = SourceFetchMetadata {
        http_status: 200,
        from_cache: false,
        not_modified: false,
        source_observed_at: new_time,
        last_checked_at: new_time,
    };
    database
        .persist_overview(fresh_job, &league, &category, &fresh_overview, metadata)
        .await
        .unwrap();
    database
        .finish_job(fresh_job, "completed", 1, 1, None)
        .await
        .unwrap();
    assert_eq!(database.price_snapshot_count().await.unwrap(), 2);
    assert_eq!(
        database
            .current_price_observed_at("stash:UniqueWeapons:timestamp-test", &league.id)
            .await
            .unwrap()
            .as_deref(),
        Some("2023-11-14T22:23:20.000Z")
    );

    let stale_cache_job = database.start_job(Some(&league.id)).await.unwrap().unwrap();
    metadata.http_status = 304;
    metadata.from_cache = false;
    metadata.not_modified = true;
    metadata.source_observed_at = source_time;
    metadata.last_checked_at = checked_later;
    database
        .persist_overview(
            stale_cache_job,
            &league,
            &category,
            &make_overview(1.0, source_time),
            metadata,
        )
        .await
        .unwrap();
    database
        .finish_job(stale_cache_job, "completed", 1, 1, None)
        .await
        .unwrap();
    assert_eq!(
        database
            .current_price("stash:UniqueWeapons:timestamp-test", &league.id)
            .await
            .unwrap(),
        Some((10.0, Some(2)))
    );
    assert_eq!(database.price_snapshot_count().await.unwrap(), 2);
    drop(database);
    cleanup(db_path);
}

#[tokio::test]
async fn collects_multiple_leagues_with_at_most_two_concurrent_categories() {
    let db_path = path("multi");
    let database = Database::connect(&db_path).await.unwrap();
    disable_except(&database, &["currency", "unique_weapons"]).await;
    database
        .set_setting("selected_leagues", r#"["League One","League Two"]"#)
        .await
        .unwrap();
    let mut source = MockSource::new(vec![league("League One"), league("League Two")]);
    source.delay = Duration::from_millis(20);
    let observed = source.clone();
    let collector = service(&database, source);
    let summary = collector
        .collect_once(CollectionRequest::default(), &CancellationToken::new())
        .await
        .unwrap();
    assert_eq!(summary.leagues_discovered, 2);
    assert_eq!(summary.leagues_collected, 2);
    assert_eq!(summary.categories_completed, 4);
    assert_eq!(summary.records_stored, 4);
    assert!(observed.max_active.load(Ordering::SeqCst) <= 2);
    assert!(observed.max_active.load(Ordering::SeqCst) >= 2);
    assert_eq!(database.current_price_count().await.unwrap(), 2);
    assert_eq!(database.currency_rate_count().await.unwrap(), 2);
    drop(collector);
    drop(database);
    cleanup(db_path);
}

#[tokio::test]
async fn category_404_is_skipped_without_damaging_health() {
    let db_path = path("unavailable");
    let database = Database::connect(&db_path).await.unwrap();
    let source = MockSource::new(vec![league("League One")]);
    source.enable_unavailable("unique_flasks");
    let collector = service(&database, source);
    let summary = collector
        .collect_once(
            CollectionRequest {
                league_id: None,
                category_id: Some("unique_flasks".into()),
                category_ids: None,
                security_context: None,
            },
            &CancellationToken::new(),
        )
        .await
        .unwrap();
    assert_eq!(summary.categories_unavailable, 1);
    assert_eq!(summary.categories_failed, 0);
    assert_eq!(
        database
            .collection_status()
            .await
            .unwrap()
            .source
            .health_status,
        "healthy"
    );
    drop(collector);
    drop(database);
    cleanup(db_path);
}

#[tokio::test]
async fn partial_category_failure_is_recorded_and_keeps_successful_values() {
    let db_path = path("partial");
    let database = Database::connect(&db_path).await.unwrap();
    disable_except(&database, &["currency", "unique_weapons"]).await;
    let source = MockSource::new(vec![league("League One")]);
    source.enable_failure("unique_weapons");
    let collector = service(&database, source);
    let summary = collector
        .collect_once(CollectionRequest::default(), &CancellationToken::new())
        .await
        .unwrap();
    assert_eq!(summary.categories_completed, 1);
    assert_eq!(summary.categories_failed, 1);
    let status = database.collection_status().await.unwrap();
    assert_eq!(status.jobs[0].status, "partial");
    assert_eq!(status.source.health_status, "degraded");
    assert_eq!(database.currency_rate_count().await.unwrap(), 1);
    assert!(!status.recent_logs.is_empty());
    drop(collector);
    drop(database);
    cleanup(db_path);
}

#[tokio::test]
async fn cancellation_finishes_active_job_and_stops_inflight_source_work() {
    let db_path = path("cancel");
    let database = Database::connect(&db_path).await.unwrap();
    let mut source = MockSource::new(vec![league("League One")]);
    source.delay = Duration::from_secs(30);
    let collector = service(&database, source);
    let token = CancellationToken::new();
    let task_collector = collector.clone();
    let task_token = token.clone();
    let task = tokio::spawn(async move {
        task_collector
            .collect_once(
                CollectionRequest {
                    league_id: None,
                    category_id: Some("unique_weapons".into()),
                    category_ids: None,
                    security_context: None,
                },
                &task_token,
            )
            .await
    });
    tokio::time::timeout(Duration::from_secs(1), async {
        loop {
            if !database.collection_status().await.unwrap().jobs.is_empty() {
                break;
            }
            sleep(Duration::from_millis(5)).await;
        }
    })
    .await
    .expect("collection job should become visible before cancellation");
    token.cancel();
    let summary = tokio::time::timeout(Duration::from_secs(1), task)
        .await
        .unwrap()
        .unwrap()
        .unwrap();
    assert!(summary.cancelled);
    assert_eq!(
        database.collection_status().await.unwrap().jobs[0].status,
        "cancelled"
    );
    drop(collector);
    drop(database);
    cleanup(db_path);
}

#[tokio::test]
async fn a_failed_category_transaction_rolls_back_its_item_write() {
    let db_path = path("rollback");
    let database = Database::connect(&db_path).await.unwrap();
    let league = league("League One");
    database
        .discover_leagues(std::slice::from_ref(&league))
        .await
        .unwrap();
    let category = database
        .market_categories(false)
        .await
        .unwrap()
        .into_iter()
        .find(|category| category.id == "unique_weapons")
        .unwrap();
    let job_id = database.start_job(Some(&league.id)).await.unwrap().unwrap();
    let overview = MarketOverview {
        observations: vec![MarketObservation {
            item_id: "stash:UniqueWeapons:rollback".into(),
            name: "Rollback item".into(),
            base_type: None,
            category_id: category.id.clone(),
            details_id: None,
            primary_value: 1.0,
            reference_currency: None,
            listing_count: Some(-1),
            metadata_json: None,
        }],
        currency_rates: Vec::new(),
        reference_currency: None,
        retrieved_at: 1_700_000_000,
    };
    assert!(database
        .persist_overview(
            job_id,
            &league,
            &category,
            &overview,
            SourceFetchMetadata {
                http_status: 200,
                from_cache: false,
                not_modified: false,
                source_observed_at: overview.retrieved_at,
                last_checked_at: overview.retrieved_at,
            }
        )
        .await
        .is_err());
    assert_eq!(database.current_market_items_count().await.unwrap(), 0);
    assert_eq!(database.current_price_count().await.unwrap(), 0);
    drop(database);
    cleanup(db_path);
}

#[tokio::test]
async fn empty_league_discovery_preserves_the_last_known_league() {
    let db_path = path("empty-leagues");
    let database = Database::connect(&db_path).await.unwrap();
    let source = MockSource::new(vec![league("League One")]);
    let collector = service(&database, source.clone());
    collector
        .collect_once(
            CollectionRequest {
                league_id: None,
                category_id: Some("currency".into()),
                category_ids: None,
                security_context: None,
            },
            &CancellationToken::new(),
        )
        .await
        .unwrap();
    source.set_leagues(Vec::new());
    let summary = collector
        .collect_once(CollectionRequest::default(), &CancellationToken::new())
        .await
        .unwrap();
    assert_eq!(summary.leagues_discovered, 0);
    assert_eq!(database.leagues(true).await.unwrap().len(), 1);
    drop(collector);
    drop(database);
    cleanup(db_path);
}
