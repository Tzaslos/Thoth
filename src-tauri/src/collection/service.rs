use std::{
    collections::HashMap,
    sync::{
        atomic::{AtomicU64, Ordering},
        Arc,
    },
    time::Duration,
};

use futures_util::stream::{FuturesUnordered, StreamExt};
use serde::Serialize;
use tokio::{sync::Mutex, time::sleep};
use tokio_util::sync::CancellationToken;

use super::settings::CollectionSettings;
use crate::{
    db::Database,
    error::AppError,
    sources::{League, MarketCategory, MarketSource, SourceError},
};

static NEXT_RUN_ID: AtomicU64 = AtomicU64::new(1);
#[derive(Debug, Clone, Default)]
pub struct CollectionRequest {
    pub league_id: Option<String>,
    pub category_id: Option<String>,
    pub category_ids: Option<Vec<String>>,
    pub security_context: Option<SecurityCollectionContext>,
}

#[derive(Debug, Clone)]
pub struct SecurityCollectionContext {
    pub client_id: String,
    pub transport: String,
    pub approval_id: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CollectionRunSummary {
    pub leagues_discovered: usize,
    pub leagues_collected: usize,
    pub categories_completed: usize,
    pub categories_unavailable: usize,
    pub categories_failed: usize,
    pub records_retrieved: i64,
    pub records_stored: i64,
    pub cancelled: bool,
    pub message: Option<String>,
}

#[derive(Clone)]
pub struct CollectionService {
    database: Database,
    source: Arc<dyn MarketSource>,
    active_runs: Arc<Mutex<HashMap<String, CancellationToken>>>,
    shutdown: CancellationToken,
}

impl CollectionService {
    pub fn new(database: Database, source: Arc<dyn MarketSource>) -> Self {
        Self {
            database,
            source,
            active_runs: Arc::new(Mutex::new(HashMap::new())),
            shutdown: CancellationToken::new(),
        }
    }

    pub async fn start_manual(&self, request: CollectionRequest) -> Result<String, AppError> {
        let id = format!(
            "manual-{}-{}",
            std::process::id(),
            NEXT_RUN_ID.fetch_add(1, Ordering::Relaxed)
        );
        let cancellation = self.shutdown.child_token();
        self.active_runs
            .lock()
            .await
            .insert(id.clone(), cancellation.clone());
        let service = self.clone();
        let run_id = id.clone();
        tokio::spawn(async move {
            if let Err(error) = service.collect_once(request, &cancellation).await {
                tracing::error!(run_id = %run_id, error = %error, "Manual market collection failed");
            }
            service.active_runs.lock().await.remove(&run_id);
        });
        Ok(id)
    }

    pub async fn cancel_manual(&self, id: &str) -> bool {
        if let Some(token) = self.active_runs.lock().await.get(id) {
            token.cancel();
            true
        } else {
            false
        }
    }

    pub fn cancel_all(&self) {
        self.shutdown.cancel();
    }

    pub async fn run_scheduler(&self, once: bool) -> Result<(), AppError> {
        loop {
            if self.shutdown.is_cancelled() {
                return Ok(());
            }
            let settings = CollectionSettings::load(&self.database).await?;
            if !settings.source_enabled {
                self.database
                    .update_source_health(
                        "unavailable",
                        Some("Source disabled in local settings"),
                        false,
                    )
                    .await?;
                if once {
                    return Ok(());
                }
            } else if settings.automatic_collection || once {
                match self
                    .collect_once(CollectionRequest::default(), &self.shutdown)
                    .await
                {
                    Ok(summary) => tracing::info!(?summary, "Collection cycle finished"),
                    Err(AppError::Source(SourceError::Cancelled)) => return Ok(()),
                    Err(error) => tracing::error!(error = %error, "Collection cycle failed"),
                }
                if once {
                    return Ok(());
                }
            }

            let delay = settings.interval.max(Duration::from_secs(60));
            tokio::select! {
                _ = self.shutdown.cancelled() => return Ok(()),
                _ = sleep(delay) => {},
            }
        }
    }

    pub async fn collect_once(
        &self,
        request: CollectionRequest,
        cancellation: &CancellationToken,
    ) -> Result<CollectionRunSummary, AppError> {
        if cancellation.is_cancelled() {
            return Err(SourceError::Cancelled.into());
        }
        let settings = CollectionSettings::load(&self.database).await?;
        if !settings.source_enabled {
            return Err(AppError::Collection("poe.ninja is disabled".into()));
        }

        self.database.mark_source_attempted().await?;
        let request_audit = request.security_context.clone();
        let discovery_started = std::time::Instant::now();
        let (leagues, discovery_metadata) = match self.source.fetch_leagues(cancellation).await {
            Ok(result) => result,
            Err(error) => {
                self.log_network_event(
                    request_audit.as_ref(),
                    None,
                    &[],
                    match &error {
                        SourceError::HttpStatus(code) => Some(*code),
                        _ => None,
                    },
                    discovery_started.elapsed().as_millis(),
                    Some(source_failure_class(&error)),
                )
                .await?;
                let message = safe_error_message(&error);
                self.database
                    .update_source_health("degraded", Some(&message), false)
                    .await?;
                self.database
                    .log_collection_event(
                        None,
                        None,
                        None,
                        "league_discovery",
                        "failed",
                        Some(&message),
                    )
                    .await?;
                return Err(AppError::Source(error));
            }
        };
        self.log_network_event(
            request_audit.as_ref(),
            None,
            &[],
            Some(discovery_metadata.http_status),
            discovery_started.elapsed().as_millis(),
            None,
        )
        .await?;
        self.database.discover_leagues(&leagues).await?;

        let selected = if let Some(league_id) = request.league_id.as_ref() {
            vec![leagues
                .iter()
                .find(|league| &league.id == league_id)
                .cloned()
                .ok_or_else(|| {
                    AppError::InvalidSetting("unknown or inactive league identifier".into())
                })?]
        } else if !settings.selected_leagues.is_empty() {
            let mut selected = Vec::new();
            for id in &settings.selected_leagues {
                if let Some(league) = leagues.iter().find(|league| league.id == *id) {
                    selected.push(league.clone());
                }
            }
            selected
        } else {
            leagues.first().cloned().into_iter().collect()
        };

        let categories = if let Some(category_id) = request.category_id.as_ref() {
            let category = self
                .database
                .market_categories(false)
                .await?
                .into_iter()
                .find(|category| category.id == *category_id)
                .ok_or_else(|| AppError::InvalidSetting("unknown market category".into()))?;
            vec![category]
        } else if let Some(category_ids) = request.category_ids.as_ref() {
            let available = self.database.market_categories(true).await?;
            let mut selected = Vec::with_capacity(category_ids.len());
            for category_id in category_ids {
                selected.push(
                    available
                        .iter()
                        .find(|category| &category.id == category_id)
                        .cloned()
                        .ok_or_else(|| {
                            AppError::InvalidSetting(
                                "unknown, disabled, or unsupported market category".into(),
                            )
                        })?,
                );
            }
            selected
        } else {
            self.database.market_categories(true).await?
        };

        let mut summary = CollectionRunSummary {
            leagues_discovered: leagues.len(),
            ..Default::default()
        };
        if selected.is_empty() {
            summary.message = Some("No selected or currently available leagues".into());
            self.database
                .update_source_health("healthy", summary.message.as_deref(), true)
                .await?;
            return Ok(summary);
        }

        let concurrency = settings.max_concurrent_requests.clamp(1, 2);
        let mut any_error = false;
        let mut any_success = false;
        for league in selected {
            if cancellation.is_cancelled() {
                summary.cancelled = true;
                break;
            }
            let Some(job_id) = self.database.start_job(Some(&league.id)).await? else {
                self.database
                    .log_collection_event(
                        None,
                        Some(&league.id),
                        None,
                        "collection_start",
                        "skipped",
                        Some("A collection job is already running for this league"),
                    )
                    .await?;
                continue;
            };
            summary.leagues_collected += 1;
            let (retrieved, stored, completed, unavailable, failed, cancelled) = self
                .collect_league(
                    job_id,
                    &league,
                    &categories,
                    concurrency,
                    cancellation,
                    request_audit.as_ref(),
                )
                .await?;
            summary.records_retrieved += retrieved;
            summary.records_stored += stored;
            summary.categories_completed += completed;
            summary.categories_unavailable += unavailable;
            summary.categories_failed += failed;
            any_success |= completed > 0 || unavailable > 0;
            any_error |= failed > 0;
            if cancelled {
                summary.cancelled = true;
                break;
            }
        }

        let (health, health_message, succeeded) = if summary.cancelled {
            ("degraded", Some("Collection cancelled".to_owned()), false)
        } else if any_error && any_success {
            (
                "degraded",
                Some("Some market categories could not be collected".to_owned()),
                true,
            )
        } else if any_error {
            (
                "unavailable",
                Some("Market requests failed for every attempted category".to_owned()),
                false,
            )
        } else {
            ("healthy", None, true)
        };
        self.database
            .update_source_health(health, health_message.as_deref(), succeeded)
            .await?;
        summary.message = health_message;
        Ok(summary)
    }

    async fn collect_league(
        &self,
        job_id: i64,
        league: &League,
        categories: &[MarketCategory],
        concurrency: usize,
        cancellation: &CancellationToken,
        security_context: Option<&SecurityCollectionContext>,
    ) -> Result<(i64, i64, usize, usize, usize, bool), AppError> {
        let mut categories = categories.iter().cloned();
        let mut pending = FuturesUnordered::new();
        for _ in 0..concurrency {
            if let Some(category) = categories.next() {
                pending.push(self.collect_category(
                    job_id,
                    league.clone(),
                    category,
                    cancellation.clone(),
                    security_context.cloned(),
                ));
            }
        }

        let mut retrieved = 0;
        let mut stored = 0;
        let mut completed = 0;
        let mut unavailable = 0;
        let mut failed = 0;
        let mut cancelled = false;
        while !pending.is_empty() {
            let result = tokio::select! {
                _ = cancellation.cancelled() => { cancelled = true; break; },
                result = pending.next() => result,
            };
            if let Some(result) = result {
                match result {
                    Ok(CategoryResult::Stored(count)) => {
                        completed += 1;
                        retrieved += count;
                        stored += count;
                    }
                    Ok(CategoryResult::Unavailable) => unavailable += 1,
                    Err(SourceError::Cancelled) => {
                        cancelled = true;
                        break;
                    }
                    Err(error) => {
                        failed += 1;
                        tracing::warn!(job_id, error = %safe_error_message(&error), "Market category collection failed");
                    }
                }
                if let Some(category) = categories.next() {
                    pending.push(self.collect_category(
                        job_id,
                        league.clone(),
                        category,
                        cancellation.clone(),
                        security_context.cloned(),
                    ));
                }
            }
        }
        drop(pending);
        let status = if cancelled {
            "cancelled"
        } else if failed > 0 && (completed > 0 || unavailable > 0) {
            "partial"
        } else if failed > 0 {
            "failed"
        } else {
            "completed"
        };
        let failure = (failed > 0).then(|| format!("{failed} category request(s) failed"));
        self.database
            .finish_job(job_id, status, retrieved, stored, failure.as_deref())
            .await?;
        Ok((retrieved, stored, completed, unavailable, failed, cancelled))
    }

    async fn collect_category(
        &self,
        job_id: i64,
        league: League,
        category: MarketCategory,
        cancellation: CancellationToken,
        security_context: Option<SecurityCollectionContext>,
    ) -> Result<CategoryResult, SourceError> {
        let request_started = std::time::Instant::now();
        let (overview, metadata) = match self
            .source
            .fetch_overview(&league, &category, &cancellation)
            .await
        {
            Ok(result) => result,
            Err(SourceError::HttpStatus(404)) => {
                self.log_network_event(
                    security_context.as_ref(),
                    Some(&league.id),
                    &[category.id.clone()],
                    Some(404),
                    request_started.elapsed().as_millis(),
                    Some("http_404"),
                )
                .await
                .map_err(|_| SourceError::Cache)?;
                self.database
                    .log_collection_event(
                        Some(job_id),
                        Some(&league.id),
                        Some(&category.id),
                        "category_collection",
                        "unavailable",
                        Some("Category is not available for this league (HTTP 404)"),
                    )
                    .await
                    .map_err(|_| SourceError::Cache)?;
                return Ok(CategoryResult::Unavailable);
            }
            Err(error) => {
                self.log_network_event(
                    security_context.as_ref(),
                    Some(&league.id),
                    &[category.id.clone()],
                    match &error {
                        SourceError::HttpStatus(code) => Some(*code),
                        _ => None,
                    },
                    request_started.elapsed().as_millis(),
                    Some(source_failure_class(&error)),
                )
                .await
                .map_err(|_| SourceError::Cache)?;
                let message = safe_error_message(&error);
                self.database
                    .log_collection_event(
                        Some(job_id),
                        Some(&league.id),
                        Some(&category.id),
                        "category_collection",
                        "failed",
                        Some(&message),
                    )
                    .await
                    .map_err(|_| SourceError::Cache)?;
                return Err(error);
            }
        };
        self.log_network_event(
            security_context.as_ref(),
            Some(&league.id),
            &[category.id.clone()],
            Some(metadata.http_status),
            request_started.elapsed().as_millis(),
            None,
        )
        .await
        .map_err(|_| SourceError::Cache)?;
        let rows = overview.observations.len() as i64;
        let reference_currency = overview.reference_currency.as_deref().unwrap_or("none");
        let checked_at = metadata.collection_checked_at();
        self.database
            .persist_overview(job_id, &league, &category, &overview, metadata)
            .await
            .map_err(|_| SourceError::Cache)?;
        if metadata.http_status == 200
            && !metadata.from_cache
            && !metadata.not_modified
            && category.collection_type == "stash"
        {
            let alerts = crate::watchlists::WatchlistService::new(self.database.clone());
            for observation in &overview.observations {
                if let Err(error) = alerts
                    .evaluate_new_price(
                        &observation.item_id,
                        &league.id,
                        &category.id,
                        metadata.source_observed_at,
                        observation.primary_value,
                        observation.reference_currency.as_deref(),
                    )
                    .await
                {
                    tracing::warn!(item_id=%observation.item_id, error=%error, "Watchlist alert evaluation failed after market observation persistence");
                    let _ = self
                        .database
                        .log_collection_event(
                            Some(job_id),
                            Some(&league.id),
                            Some(&category.id),
                            "watchlist_alert_evaluation",
                            "failed",
                            Some("Alert evaluation failed; collection data was retained"),
                        )
                        .await;
                }
            }
        }
        self.database
            .log_collection_event(
                Some(job_id),
                Some(&league.id),
                Some(&category.id),
                "source_response",
                "completed",
                Some(&format!(
                    "HTTP {}; cache={}; checked at {checked_at}; observed at {}; stored {rows} market items; reference currency={reference_currency}",
                    metadata.http_status,
                    metadata.from_cache || metadata.not_modified,
                    overview.retrieved_at
                )),
            )
            .await
            .map_err(|_| SourceError::Cache)?;
        Ok(CategoryResult::Stored(rows))
    }

    async fn log_network_event(
        &self,
        context: Option<&SecurityCollectionContext>,
        league_id: Option<&str>,
        categories: &[String],
        http_status: Option<u16>,
        duration_ms: u128,
        failure: Option<&str>,
    ) -> Result<(), AppError> {
        let categories_json = serde_json::to_string(categories).unwrap_or_else(|_| "[]".into());
        let (client_id, transport, operation, approval_id) = match context {
            Some(context) => (
                Some(context.client_id.as_str()),
                context.transport.as_str(),
                "request_market_refresh",
                context.approval_id.as_deref(),
            ),
            None => (None, "system", "market_collection", None),
        };
        sqlx::query("INSERT INTO network_audit(client_id,transport,operation,source_id,league_id,category_ids_json,decision,approval_id,http_status,duration_ms,failure_classification) VALUES(?,?,?,'poe_ninja',?,?,?, ?,?,?,?)")
            .bind(client_id).bind(transport).bind(operation).bind(league_id).bind(categories_json)
            .bind(if failure.is_some() { "failed" } else { "completed" })
            .bind(approval_id).bind(http_status.map(i64::from))
            .bind(duration_ms.min(i64::MAX as u128) as i64).bind(failure)
            .execute(&self.database.pool).await?;
        Ok(())
    }
}

enum CategoryResult {
    Stored(i64),
    Unavailable,
}

fn safe_error_message(error: &SourceError) -> String {
    match error {
        SourceError::HttpStatus(404) => {
            "Category is not available for this league (HTTP 404)".into()
        }
        SourceError::HttpStatus(code) => format!("Market source returned HTTP {code}"),
        other => other.to_string(),
    }
}

fn source_failure_class(error: &SourceError) -> &'static str {
    match error {
        SourceError::Timeout => "timeout",
        SourceError::HttpStatus(_) => "http_error",
        SourceError::RateLimited => "rate_limited",
        SourceError::ResponseTooLarge => "response_too_large",
        SourceError::UnapprovedHost => "network_policy_rejected",
        SourceError::Cancelled => "cancelled",
        _ => "source_failure",
    }
}
