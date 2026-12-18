use std::{path::Path, time::Duration};

use serde::Serialize;
use sqlx::{
    sqlite::{SqliteConnectOptions, SqliteJournalMode},
    SqlitePool,
};

use crate::{
    analytics::{
        AnalyticsCurrencyCandidate, AnalyticsItemCandidate, CurrencyHistoryRecord,
        PriceHistoryRecord, RetentionPolicy, RetentionPreview, RetentionResult,
    },
    error::AppError,
    sources::{
        CurrencyRateObservation, League, MarketCategory, MarketObservation, MarketOverview,
        SourceFetchMetadata,
    },
};

#[cfg(test)]
pub(crate) static MIGRATOR: sqlx::migrate::Migrator = sqlx::migrate!();
#[cfg(not(test))]
pub(crate) static MIGRATOR: sqlx::migrate::Migrator = sqlx::migrate!();

#[derive(Clone)]
pub struct Database {
    pub(crate) pool: SqlitePool,
}

#[derive(Debug, Clone)]
pub struct CacheEntry {
    pub response_body: String,
    pub etag: Option<String>,
    pub last_modified: Option<String>,
    pub cache_control: Option<String>,
    pub expires_at: i64,
    pub fetched_at: i64,
    pub last_checked_at: i64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DataSourceHealth {
    pub source_id: String,
    pub name: String,
    pub enabled: bool,
    pub health_status: String,
    pub last_successful_collection: Option<String>,
    pub last_attempted_collection: Option<String>,
    pub health_message: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CollectionJobSummary {
    pub job_id: i64,
    pub source_id: String,
    pub league_id: Option<String>,
    pub started_at: String,
    pub completed_at: Option<String>,
    pub status: String,
    pub records_retrieved: i64,
    pub records_stored: i64,
    pub failure_information: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CollectionLogEntry {
    pub log_id: i64,
    pub logged_at: String,
    pub job_id: Option<i64>,
    pub league_id: Option<String>,
    pub category_id: Option<String>,
    pub event_type: String,
    pub status: String,
    pub diagnostic_message: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CollectionStatus {
    pub source: DataSourceHealth,
    pub jobs: Vec<CollectionJobSummary>,
    pub recent_logs: Vec<CollectionLogEntry>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CurrentPriceRecord {
    pub item_id: String,
    pub item_name: String,
    pub league_id: String,
    pub source_id: String,
    pub category_id: String,
    pub primary_value: f64,
    pub reference_currency: Option<String>,
    pub listing_count: Option<i64>,
    pub observed_at: i64,
    pub collection_job_id: Option<i64>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CurrentCurrencyRate {
    pub currency_id: String,
    pub currency_name: String,
    pub item_id: String,
    pub league_id: String,
    pub source_id: String,
    pub category_id: String,
    pub reference_currency: String,
    pub exchange_rate: Option<f64>,
    pub primary_value: f64,
    pub volume_primary_value: Option<f64>,
    pub observed_at: i64,
}

impl Database {
    pub async fn connect(path: &Path) -> Result<Self, AppError> {
        let options = SqliteConnectOptions::new()
            .filename(path)
            .create_if_missing(true)
            .foreign_keys(true)
            .journal_mode(SqliteJournalMode::Wal)
            .busy_timeout(Duration::from_secs(5));

        let pool = SqlitePool::connect_with(options).await?;
        MIGRATOR.run(&pool).await?;

        if let Some(days) = sqlx::query_scalar::<_, String>(
            "SELECT value FROM app_settings WHERE key='security_audit_retention_days'",
        )
        .fetch_optional(&pool)
        .await?
        .and_then(|value| value.parse::<u32>().ok())
        .filter(|days| (7..=3650).contains(days))
        {
            sqlx::query("DELETE FROM network_audit WHERE recorded_at < strftime('%Y-%m-%dT%H:%M:%fZ','now', ?)")
                .bind(format!("-{days} days")).execute(&pool).await?;
        }

        sqlx::query_scalar::<_, i64>("SELECT COUNT(*) FROM app_settings")
            .fetch_one(&pool)
            .await?;
        sqlx::query(
            "UPDATE collection_jobs SET status = 'failed', \
             completed_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now'), \
             failure_information = 'Previous process stopped before completion' \
             WHERE status = 'running' AND julianday(started_at) < julianday('now', '-5 minutes')",
        )
        .execute(&pool)
        .await?;

        Ok(Self { pool })
    }

    pub async fn backup_into(&self, destination: &Path) -> Result<(), AppError> {
        if destination.exists() {
            return Err(AppError::InvalidSetting(
                "backup destination already exists".into(),
            ));
        }
        let destination = destination
            .to_str()
            .ok_or_else(|| AppError::InvalidSetting("backup path is not valid UTF-8".into()))?;
        sqlx::query("VACUUM INTO ?")
            .bind(destination)
            .execute(&self.pool)
            .await?;
        Ok(())
    }

    pub async fn close(&self) {
        self.pool.close().await;
    }

    pub async fn settings(&self) -> Result<Vec<(String, String)>, AppError> {
        Ok(sqlx::query_as::<_, (String, String)>(
            "SELECT key, value FROM app_settings ORDER BY key",
        )
        .fetch_all(&self.pool)
        .await?)
    }

    pub async fn setting(&self, key: &str) -> Result<Option<String>, AppError> {
        Ok(
            sqlx::query_scalar("SELECT value FROM app_settings WHERE key = ?")
                .bind(key)
                .fetch_optional(&self.pool)
                .await?,
        )
    }

    pub async fn set_setting(&self, key: &str, value: &str) -> Result<(), AppError> {
        let mut tx = self.pool.begin().await?;
        sqlx::query(
            "INSERT INTO app_settings (key, value) VALUES (?, ?) \
             ON CONFLICT(key) DO UPDATE SET value = excluded.value, \
             updated_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now')",
        )
        .bind(key)
        .bind(value)
        .execute(&mut *tx)
        .await?;
        if key == "source_poe_ninja_enabled" {
            sqlx::query("UPDATE data_sources SET enabled = ? WHERE source_id = 'poe_ninja'")
                .bind(value == "true")
                .execute(&mut *tx)
                .await?;
        }
        tx.commit().await?;
        Ok(())
    }

    pub async fn set_category_enabled(
        &self,
        category_id: &str,
        enabled: bool,
    ) -> Result<(), AppError> {
        let result = sqlx::query("UPDATE market_categories SET enabled = ? WHERE category_id = ?")
            .bind(enabled)
            .bind(category_id)
            .execute(&self.pool)
            .await?;
        if result.rows_affected() == 0 {
            return Err(AppError::InvalidSetting("unknown market category".into()));
        }
        Ok(())
    }

    pub async fn market_categories(
        &self,
        enabled_only: bool,
    ) -> Result<Vec<MarketCategory>, AppError> {
        let sql = if enabled_only {
            "SELECT category_id, display_name, api_category, collection_type, enabled FROM market_categories WHERE enabled = 1 ORDER BY collection_type, display_name"
        } else {
            "SELECT category_id, display_name, api_category, collection_type, enabled FROM market_categories ORDER BY collection_type, display_name"
        };
        let rows = sqlx::query_as::<_, (String, String, String, String, bool)>(sql)
            .fetch_all(&self.pool)
            .await?;
        Ok(rows
            .into_iter()
            .map(
                |(id, display_name, api_category, collection_type, enabled)| MarketCategory {
                    id,
                    display_name,
                    api_category,
                    collection_type,
                    enabled,
                },
            )
            .collect())
    }

    pub async fn leagues(&self, active_only: bool) -> Result<Vec<League>, AppError> {
        let sql = if active_only {
            "SELECT league_id, name, active FROM leagues WHERE active = 1 ORDER BY first_discovered_at, name"
        } else {
            "SELECT league_id, name, active FROM leagues ORDER BY active DESC, first_discovered_at, name"
        };
        let rows = sqlx::query_as::<_, (String, String, bool)>(sql)
            .fetch_all(&self.pool)
            .await?;
        Ok(rows
            .into_iter()
            .map(|(id, name, active)| League { id, name, active })
            .collect())
    }

    pub async fn discover_leagues(&self, leagues: &[League]) -> Result<(), AppError> {
        if leagues.is_empty() {
            return Ok(());
        }
        let mut tx = self.pool.begin().await?;
        sqlx::query("UPDATE leagues SET active = 0")
            .execute(&mut *tx)
            .await?;
        for league in leagues {
            sqlx::query(
                "INSERT INTO leagues (league_id, name, active) VALUES (?, ?, 1) \
                 ON CONFLICT(league_id) DO UPDATE SET name = excluded.name, active = 1, \
                 last_discovered_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now')",
            )
            .bind(&league.id)
            .bind(&league.name)
            .execute(&mut *tx)
            .await?;
        }
        tx.commit().await?;
        Ok(())
    }

    pub async fn load_http_cache(&self, cache_key: &str) -> Result<Option<CacheEntry>, AppError> {
        Ok(sqlx::query_as::<_, (String, Option<String>, Option<String>, Option<String>, i64, i64, i64)>(
            "SELECT response_body, etag, last_modified, cache_control, expires_at, fetched_at, last_checked_at \
             FROM http_response_cache WHERE cache_key = ?",
        )
        .bind(cache_key)
        .fetch_optional(&self.pool)
        .await?
        .map(|(response_body, etag, last_modified, cache_control, expires_at, fetched_at, last_checked_at)| CacheEntry {
            response_body, etag, last_modified, cache_control, expires_at, fetched_at, last_checked_at,
        }))
    }

    pub async fn store_http_cache(
        &self,
        cache_key: &str,
        entry: &CacheEntry,
    ) -> Result<(), AppError> {
        sqlx::query(
            "INSERT INTO http_response_cache (cache_key, response_body, etag, last_modified, cache_control, expires_at, fetched_at, last_checked_at) \
             VALUES (?, ?, ?, ?, ?, ?, ?, ?) \
             ON CONFLICT(cache_key) DO UPDATE SET response_body = excluded.response_body, etag = excluded.etag, \
             last_modified = excluded.last_modified, cache_control = excluded.cache_control, \
             expires_at = excluded.expires_at, fetched_at = excluded.fetched_at, last_checked_at = excluded.last_checked_at",
        )
        .bind(cache_key)
        .bind(&entry.response_body)
        .bind(&entry.etag)
        .bind(&entry.last_modified)
        .bind(&entry.cache_control)
        .bind(entry.expires_at)
        .bind(entry.fetched_at)
        .bind(entry.last_checked_at)
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    pub async fn mark_source_attempted(&self) -> Result<(), AppError> {
        sqlx::query("UPDATE data_sources SET last_attempted_collection = strftime('%Y-%m-%dT%H:%M:%fZ', 'now') WHERE source_id = 'poe_ninja'")
            .execute(&self.pool)
            .await?;
        Ok(())
    }

    pub async fn update_source_health(
        &self,
        status: &str,
        message: Option<&str>,
        succeeded: bool,
    ) -> Result<(), AppError> {
        sqlx::query(
            "UPDATE data_sources SET health_status = ?, health_message = ?, \
             last_successful_collection = CASE WHEN ? THEN strftime('%Y-%m-%dT%H:%M:%fZ', 'now') ELSE last_successful_collection END \
             WHERE source_id = 'poe_ninja'",
        )
        .bind(status)
        .bind(message)
        .bind(succeeded)
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    pub async fn source_health(&self) -> Result<DataSourceHealth, AppError> {
        let (source_id, name, enabled, health_status, last_successful_collection, last_attempted_collection, health_message) = sqlx::query_as::<_, (String, String, bool, String, Option<String>, Option<String>, Option<String>)>(
            "SELECT source_id, name, enabled, health_status, last_successful_collection, last_attempted_collection, health_message \
             FROM data_sources WHERE source_id = 'poe_ninja'",
        )
        .fetch_one(&self.pool)
        .await?;
        Ok(DataSourceHealth {
            source_id,
            name,
            enabled,
            health_status,
            last_successful_collection,
            last_attempted_collection,
            health_message,
        })
    }

    pub async fn start_job(&self, league_id: Option<&str>) -> Result<Option<i64>, AppError> {
        if let Some(league_id) = league_id {
            let running = sqlx::query_scalar::<_, i64>(
                "SELECT job_id FROM collection_jobs WHERE source_id = 'poe_ninja' AND league_id = ? AND status = 'running' LIMIT 1",
            )
            .bind(league_id)
            .fetch_optional(&self.pool)
            .await?;
            if running.is_some() {
                return Ok(None);
            }
        }
        let result = sqlx::query(
            "INSERT OR IGNORE INTO collection_jobs (source_id, league_id, started_at, status) \
             VALUES ('poe_ninja', ?, strftime('%Y-%m-%dT%H:%M:%fZ', 'now'), 'running')",
        )
        .bind(league_id)
        .execute(&self.pool)
        .await?;
        Ok((result.rows_affected() > 0).then_some(result.last_insert_rowid()))
    }

    pub async fn persist_overview(
        &self,
        job_id: i64,
        league: &League,
        category: &MarketCategory,
        overview: &MarketOverview,
        fetch: SourceFetchMetadata,
    ) -> Result<i64, AppError> {
        let mut tx = self.pool.begin().await?;
        let fresh_observation =
            fetch.http_status == 200 && !fetch.from_cache && !fetch.not_modified;
        let observed_at = fetch.source_observed_at;
        for observation in &overview.observations {
            upsert_item(&mut tx, observation, observed_at).await?;
            if category.collection_type == "stash" {
                upsert_current_price(&mut tx, job_id, league, category, observation, observed_at)
                    .await?;
                if fresh_observation {
                    insert_price_snapshot(
                        &mut tx,
                        job_id,
                        league,
                        category,
                        observation,
                        observed_at,
                    )
                    .await?;
                }
            }
        }
        for rate in &overview.currency_rates {
            upsert_currency_rate(&mut tx, league, rate, observed_at).await?;
            if fresh_observation {
                insert_currency_snapshot(&mut tx, job_id, league, rate, observed_at).await?;
            }
        }
        // Exchange observations also create rate rows, but remain one market record.
        let count = overview.observations.len() as i64;
        insert_log(
            &mut tx,
            Some(job_id),
            Some(&league.id),
            Some(&category.id),
            "category_collection",
            "completed",
            Some(&format!("Processed {count} records")),
        )
        .await?;
        tx.commit().await?;
        Ok(count)
    }

    pub async fn log_collection_event(
        &self,
        job_id: Option<i64>,
        league_id: Option<&str>,
        category_id: Option<&str>,
        event_type: &str,
        status: &str,
        message: Option<&str>,
    ) -> Result<(), AppError> {
        let mut tx = self.pool.begin().await?;
        insert_log(
            &mut tx,
            job_id,
            league_id,
            category_id,
            event_type,
            status,
            message,
        )
        .await?;
        tx.commit().await?;
        Ok(())
    }

    pub async fn finish_job(
        &self,
        job_id: i64,
        status: &str,
        retrieved: i64,
        stored: i64,
        failure: Option<&str>,
    ) -> Result<(), AppError> {
        sqlx::query(
            "UPDATE collection_jobs SET status = ?, completed_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now'), \
             records_retrieved = ?, records_stored = ?, failure_information = ? WHERE job_id = ?",
        )
        .bind(status)
        .bind(retrieved)
        .bind(stored)
        .bind(failure)
        .bind(job_id)
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    pub async fn collection_status(&self) -> Result<CollectionStatus, AppError> {
        let source = self.source_health().await?;
        let jobs = sqlx::query_as::<_, (i64, String, Option<String>, String, Option<String>, String, i64, i64, Option<String>)>(
            "SELECT job_id, source_id, league_id, started_at, completed_at, status, records_retrieved, records_stored, failure_information \
             FROM collection_jobs ORDER BY job_id DESC LIMIT 40",
        )
        .fetch_all(&self.pool)
        .await?
        .into_iter()
        .map(|(job_id, source_id, league_id, started_at, completed_at, status, records_retrieved, records_stored, failure_information)| CollectionJobSummary {
            job_id, source_id, league_id, started_at, completed_at, status, records_retrieved, records_stored, failure_information,
        })
        .collect();
        let recent_logs = sqlx::query_as::<_, (i64, String, Option<i64>, Option<String>, Option<String>, String, String, Option<String>)>(
            "SELECT log_id, logged_at, job_id, league_id, category_id, event_type, status, diagnostic_message \
             FROM collection_logs ORDER BY log_id DESC LIMIT 80",
        )
        .fetch_all(&self.pool)
        .await?
        .into_iter()
        .map(|(log_id, logged_at, job_id, league_id, category_id, event_type, status, diagnostic_message)| CollectionLogEntry {
            log_id, logged_at, job_id, league_id, category_id, event_type, status, diagnostic_message,
        })
        .collect();
        Ok(CollectionStatus {
            source,
            jobs,
            recent_logs,
        })
    }

    pub async fn price_history_records(
        &self,
        item_id: &str,
        league_id: &str,
        category_id: Option<&str>,
        from: Option<i64>,
        to: Option<i64>,
        limit: u32,
        offset: u32,
    ) -> Result<Vec<PriceHistoryRecord>, AppError> {
        let mut sql = String::from(
            "SELECT s.snapshot_id, s.item_id, i.item_name, s.league_id, s.source_id, s.category_id, \
             s.primary_value, s.reference_currency, s.listing_count, s.source_observed_at, s.collection_job_id \
             FROM market_price_snapshots s JOIN market_items i ON i.item_id = s.item_id \
             WHERE s.item_id = ? AND s.league_id = ?",
        );
        if category_id.is_some() {
            sql.push_str(" AND s.category_id = ?");
        }
        if from.is_some() {
            sql.push_str(" AND s.source_observed_at >= ?");
        }
        if to.is_some() {
            sql.push_str(" AND s.source_observed_at <= ?");
        }
        sql.push_str(" ORDER BY s.source_observed_at DESC, s.snapshot_id DESC LIMIT ? OFFSET ?");
        let mut query = sqlx::query_as::<
            _,
            (
                i64,
                String,
                String,
                String,
                String,
                String,
                f64,
                Option<String>,
                Option<i64>,
                i64,
                i64,
            ),
        >(&sql)
        .bind(item_id)
        .bind(league_id);
        if let Some(value) = category_id {
            query = query.bind(value);
        }
        if let Some(value) = from {
            query = query.bind(value);
        }
        if let Some(value) = to {
            query = query.bind(value);
        }
        let rows = query
            .bind(limit.clamp(1, 10_000) as i64)
            .bind(offset.min(1_000_000) as i64)
            .fetch_all(&self.pool)
            .await?
            .into_iter()
            .map(
                |(
                    snapshot_id,
                    item_id,
                    item_name,
                    league_id,
                    source_id,
                    category_id,
                    primary_value,
                    reference_currency,
                    listing_count,
                    source_observed_at,
                    collection_job_id,
                )| PriceHistoryRecord {
                    snapshot_id,
                    item_id,
                    item_name,
                    league_id,
                    source_id,
                    category_id,
                    primary_value,
                    reference_currency,
                    listing_count,
                    source_observed_at,
                    collection_job_id,
                },
            )
            .collect::<Vec<_>>();
        Ok(rows)
    }

    pub async fn currency_history_records(
        &self,
        currency_id: &str,
        league_id: &str,
        category_id: Option<&str>,
        from: Option<i64>,
        to: Option<i64>,
        limit: u32,
        offset: u32,
    ) -> Result<Vec<CurrencyHistoryRecord>, AppError> {
        let mut sql = String::from(
            "SELECT snapshot_id, currency_id, currency_name, item_id, league_id, source_id, category_id, \
             reference_currency, secondary_reference_currency, exchange_rate, primary_value, volume_primary_value, \
             max_volume_currency, max_volume_rate, source_observed_at, collection_job_id \
             FROM currency_rate_snapshots WHERE currency_id = ? AND league_id = ?",
        );
        if category_id.is_some() {
            sql.push_str(" AND category_id = ?");
        }
        if from.is_some() {
            sql.push_str(" AND source_observed_at >= ?");
        }
        if to.is_some() {
            sql.push_str(" AND source_observed_at <= ?");
        }
        sql.push_str(" ORDER BY source_observed_at DESC, snapshot_id DESC LIMIT ? OFFSET ?");
        let mut query = sqlx::query_as::<
            _,
            (
                i64,
                String,
                String,
                String,
                String,
                String,
                String,
                String,
                Option<String>,
                Option<f64>,
                f64,
                Option<f64>,
                Option<String>,
                Option<f64>,
                i64,
                i64,
            ),
        >(&sql)
        .bind(currency_id)
        .bind(league_id);
        if let Some(value) = category_id {
            query = query.bind(value);
        }
        if let Some(value) = from {
            query = query.bind(value);
        }
        if let Some(value) = to {
            query = query.bind(value);
        }
        let rows = query
            .bind(limit.clamp(1, 10_000) as i64)
            .bind(offset.min(1_000_000) as i64)
            .fetch_all(&self.pool)
            .await?
            .into_iter()
            .map(
                |(
                    snapshot_id,
                    currency_id,
                    currency_name,
                    item_id,
                    league_id,
                    source_id,
                    category_id,
                    reference_currency,
                    secondary_reference_currency,
                    exchange_rate,
                    primary_value,
                    volume_primary_value,
                    max_volume_currency,
                    max_volume_rate,
                    source_observed_at,
                    collection_job_id,
                )| CurrencyHistoryRecord {
                    snapshot_id,
                    currency_id,
                    currency_name,
                    item_id,
                    league_id,
                    source_id,
                    category_id,
                    reference_currency,
                    secondary_reference_currency,
                    exchange_rate,
                    primary_value,
                    volume_primary_value,
                    max_volume_currency,
                    max_volume_rate,
                    source_observed_at,
                    collection_job_id,
                },
            )
            .collect::<Vec<_>>();
        Ok(rows)
    }

    pub async fn analytics_items(
        &self,
        league_id: &str,
        category_id: &str,
        search: &str,
        limit: u32,
    ) -> Result<Vec<AnalyticsItemCandidate>, AppError> {
        Ok(sqlx::query_as::<_, (String, String, String, f64, Option<String>, Option<i64>, String)>(
            "SELECT p.item_id, i.item_name, p.category_id, p.primary_value, p.reference_currency, p.listing_count, p.observed_at \
             FROM current_market_prices p JOIN market_items i ON i.item_id = p.item_id \
             JOIN market_categories c ON c.category_id = p.category_id \
             WHERE p.league_id = ? AND p.category_id = ? AND c.collection_type = 'stash' AND i.item_name LIKE ? \
             ORDER BY i.item_name LIMIT ?",
        )
        .bind(league_id)
        .bind(category_id)
        .bind(format!("%{}%", search.trim()))
        .bind(limit.clamp(1, 250) as i64)
        .fetch_all(&self.pool)
        .await?
        .into_iter()
        .map(|(item_id, item_name, category_id, primary_value, reference_currency, listing_count, observed_at)| AnalyticsItemCandidate {
            item_id, item_name, category_id, primary_value, reference_currency, listing_count, observed_at,
        })
        .collect())
    }

    pub async fn analytics_currencies(
        &self,
        league_id: &str,
        category_id: &str,
        search: &str,
        limit: u32,
    ) -> Result<Vec<AnalyticsCurrencyCandidate>, AppError> {
        Ok(sqlx::query_as::<_, (String, String, String, Option<f64>, f64, String, String)>(
            "SELECT r.currency_id, r.currency_name, r.category_id, r.exchange_rate, r.primary_value, r.reference_currency, r.observed_at \
             FROM currency_rates r WHERE r.league_id = ? AND r.category_id = ? AND r.currency_name LIKE ? \
             ORDER BY r.currency_name LIMIT ?",
        )
        .bind(league_id)
        .bind(category_id)
        .bind(format!("%{}%", search.trim()))
        .bind(limit.clamp(1, 250) as i64)
        .fetch_all(&self.pool)
        .await?
        .into_iter()
        .map(|(currency_id, currency_name, category_id, exchange_rate, primary_value, reference_currency, observed_at)| AnalyticsCurrencyCandidate {
            currency_id, currency_name, category_id, exchange_rate, primary_value, reference_currency, observed_at,
        })
        .collect())
    }

    pub async fn history_record_counts(&self) -> Result<(i64, i64), AppError> {
        let prices = sqlx::query_scalar::<_, i64>("SELECT COUNT(*) FROM market_price_snapshots")
            .fetch_one(&self.pool)
            .await?;
        let currencies =
            sqlx::query_scalar::<_, i64>("SELECT COUNT(*) FROM currency_rate_snapshots")
                .fetch_one(&self.pool)
                .await?;
        Ok((prices, currencies))
    }

    pub async fn current_price_record(
        &self,
        item_id: &str,
        league_id: &str,
        category_id: &str,
    ) -> Result<Option<CurrentPriceRecord>, AppError> {
        Ok(sqlx::query_as::<_, (String, String, String, String, String, f64, Option<String>, Option<i64>, i64, Option<i64>)>(
            "SELECT p.item_id, i.item_name, p.league_id, p.source_id, p.category_id, p.primary_value, p.reference_currency, p.listing_count, CAST(strftime('%s', p.observed_at) AS INTEGER), p.collection_job_id \
             FROM current_market_prices p JOIN market_items i ON i.item_id = p.item_id \
             WHERE p.item_id = ? AND p.league_id = ? AND p.category_id = ? AND i.category_id = p.category_id",
        )
        .bind(item_id)
        .bind(league_id)
        .bind(category_id)
        .fetch_optional(&self.pool)
        .await?
        .map(|(item_id, item_name, league_id, source_id, category_id, primary_value, reference_currency, listing_count, observed_at, collection_job_id)| CurrentPriceRecord {
            item_id, item_name, league_id, source_id, category_id, primary_value, reference_currency, listing_count, observed_at, collection_job_id,
        }))
    }

    pub async fn current_currency_rate_records(
        &self,
        league_id: &str,
    ) -> Result<Vec<CurrentCurrencyRate>, AppError> {
        Ok(sqlx::query_as::<_, (String, String, String, String, String, String, String, Option<f64>, f64, Option<f64>, i64)>(
            "SELECT currency_id, currency_name, item_id, league_id, source_id, category_id, reference_currency, exchange_rate, primary_value, volume_primary_value, CAST(strftime('%s', observed_at) AS INTEGER) \
             FROM currency_rates WHERE league_id = ? ORDER BY observed_at DESC, currency_name",
        )
        .bind(league_id)
        .fetch_all(&self.pool)
        .await?
        .into_iter()
        .map(|(currency_id, currency_name, item_id, league_id, source_id, category_id, reference_currency, exchange_rate, primary_value, volume_primary_value, observed_at)| CurrentCurrencyRate {
            currency_id, currency_name, item_id, league_id, source_id, category_id, reference_currency, exchange_rate, primary_value, volume_primary_value, observed_at,
        })
        .collect())
    }

    pub async fn market_summary_counts(&self, league_id: &str) -> Result<(i64, i64), AppError> {
        let items = sqlx::query_scalar::<_, i64>(
            "SELECT COUNT(*) FROM current_market_prices WHERE league_id = ?",
        )
        .bind(league_id)
        .fetch_one(&self.pool)
        .await?;
        let rate_values = sqlx::query_scalar::<_, Option<f64>>(
            "SELECT exchange_rate FROM currency_rates WHERE league_id = ?",
        )
        .bind(league_id)
        .fetch_all(&self.pool)
        .await?;
        let rates = rate_values
            .into_iter()
            .flatten()
            .filter(|value| value.is_finite() && *value > 0.0)
            .count() as i64;
        Ok((items, rates))
    }

    pub async fn latest_market_observation_timestamp(
        &self,
        league_id: Option<&str>,
    ) -> Result<Option<i64>, AppError> {
        Ok(sqlx::query_scalar::<_, Option<i64>>(
            "SELECT MAX(observed_at) FROM (
                SELECT MAX(source_observed_at) AS observed_at
                FROM market_price_snapshots WHERE (?1 IS NULL OR league_id = ?1)
                UNION ALL
                SELECT MAX(source_observed_at) AS observed_at
                FROM currency_rate_snapshots WHERE (?1 IS NULL OR league_id = ?1)
                UNION ALL
                SELECT MAX(CAST(strftime('%s', observed_at) AS INTEGER)) AS observed_at
                FROM current_market_prices WHERE (?1 IS NULL OR league_id = ?1)
                UNION ALL
                SELECT MAX(CAST(strftime('%s', observed_at) AS INTEGER)) AS observed_at
                FROM currency_rates WHERE (?1 IS NULL OR league_id = ?1)
            )",
        )
        .bind(league_id)
        .fetch_one(&self.pool)
        .await?)
    }

    pub async fn currency_reference_for_price(
        &self,
        league_id: &str,
        source_id: &str,
        collection_job_id: Option<i64>,
        observed_at: i64,
    ) -> Result<Option<(String, i64)>, AppError> {
        if let Some(job_id) = collection_job_id {
            if let Some(row) = sqlx::query_as::<_, (String, i64)>(
                "SELECT reference_currency, source_observed_at FROM currency_rate_snapshots \
                 WHERE league_id = ? AND source_id = ? AND collection_job_id = ? \
                 ORDER BY source_observed_at DESC, snapshot_id DESC LIMIT 1",
            )
            .bind(league_id)
            .bind(source_id)
            .bind(job_id)
            .fetch_optional(&self.pool)
            .await?
            {
                return Ok(Some(row));
            }
        }
        Ok(sqlx::query_as::<_, (String, i64)>(
            "SELECT reference_currency, source_observed_at FROM currency_rate_snapshots \
             WHERE league_id = ? AND source_id = ? AND source_observed_at <= ? \
             ORDER BY source_observed_at DESC, snapshot_id DESC LIMIT 1",
        )
        .bind(league_id)
        .bind(source_id)
        .bind(observed_at)
        .fetch_optional(&self.pool)
        .await?)
    }

    pub async fn compatible_currency_rate(
        &self,
        target_currency_id: &str,
        league_id: &str,
        source_id: &str,
        reference_currency: &str,
        collection_job_id: Option<i64>,
        valuation_observed_at: i64,
    ) -> Result<Option<CurrencyHistoryRecord>, AppError> {
        let minimum_at = valuation_observed_at.saturating_sub(24 * 60 * 60);
        Ok(sqlx::query_as::<_, (i64, String, String, String, String, String, String, String, Option<String>, Option<f64>, f64, Option<f64>, Option<String>, Option<f64>, i64, i64)>(
            "SELECT snapshot_id, currency_id, currency_name, item_id, league_id, source_id, category_id, reference_currency, secondary_reference_currency, exchange_rate, primary_value, volume_primary_value, max_volume_currency, max_volume_rate, source_observed_at, collection_job_id \
             FROM currency_rate_snapshots WHERE currency_id = ? AND league_id = ? AND source_id = ? \
               AND reference_currency = ? AND source_observed_at <= ? AND source_observed_at >= ? \
             ORDER BY CASE WHEN collection_job_id = ? THEN 0 ELSE 1 END, source_observed_at DESC, snapshot_id DESC LIMIT 1",
        )
        .bind(target_currency_id)
        .bind(league_id)
        .bind(source_id)
        .bind(reference_currency)
        .bind(valuation_observed_at)
        .bind(minimum_at)
        .bind(collection_job_id)
        .fetch_optional(&self.pool)
        .await?
        .map(|(snapshot_id, currency_id, currency_name, item_id, league_id, source_id, category_id, reference_currency, secondary_reference_currency, exchange_rate, primary_value, volume_primary_value, max_volume_currency, max_volume_rate, source_observed_at, collection_job_id)| CurrencyHistoryRecord {
            snapshot_id, currency_id, currency_name, item_id, league_id, source_id, category_id, reference_currency, secondary_reference_currency, exchange_rate, primary_value, volume_primary_value, max_volume_currency, max_volume_rate, source_observed_at, collection_job_id,
        }))
    }

    pub async fn retention_preview(&self) -> Result<RetentionPreview, AppError> {
        let policy = RetentionPolicy {
            unit: self
                .setting("history_retention_unit")
                .await?
                .unwrap_or_else(|| "unlimited".into()),
            amount: self
                .setting("history_retention_amount")
                .await?
                .and_then(|value| value.parse().ok())
                .unwrap_or(90),
        };
        let last_cleanup = sqlx::query_as::<_, (String, Option<String>)>(
            "SELECT logged_at, diagnostic_message FROM collection_logs WHERE event_type = 'retention_cleanup' ORDER BY log_id DESC LIMIT 1",
        ).fetch_optional(&self.pool).await?;
        let cutoff_at = retention_cutoff(&self.pool, &policy).await?;
        let (price_snapshots_to_delete, currency_snapshots_to_delete) =
            if let Some(cutoff) = cutoff_at {
                let prices = sqlx::query_scalar(
                    "SELECT COUNT(*) FROM market_price_snapshots WHERE source_observed_at < ?",
                )
                .bind(cutoff)
                .fetch_one(&self.pool)
                .await?;
                let currencies = sqlx::query_scalar(
                    "SELECT COUNT(*) FROM currency_rate_snapshots WHERE source_observed_at < ?",
                )
                .bind(cutoff)
                .fetch_one(&self.pool)
                .await?;
                (prices, currencies)
            } else {
                (0, 0)
            };
        Ok(RetentionPreview {
            policy,
            cutoff_at,
            price_snapshots_to_delete,
            currency_snapshots_to_delete,
            total_snapshots_to_delete: price_snapshots_to_delete + currency_snapshots_to_delete,
            last_cleanup_at: last_cleanup.as_ref().map(|(at, _)| at.clone()),
            last_cleanup_message: last_cleanup.and_then(|(_, message)| message),
        })
    }

    pub async fn cleanup_historical_snapshots(
        &self,
        confirmed: bool,
    ) -> Result<RetentionResult, AppError> {
        if !confirmed {
            return Err(AppError::InvalidSetting(
                "historical cleanup requires explicit confirmation".into(),
            ));
        }
        let preview = self.retention_preview().await?;
        let Some(cutoff_at) = preview.cutoff_at else {
            return Err(AppError::InvalidSetting(
                "unlimited retention has no cleanup to execute".into(),
            ));
        };
        let mut tx = self.pool.begin().await?;
        let deleted_price_snapshots =
            sqlx::query("DELETE FROM market_price_snapshots WHERE source_observed_at < ?")
                .bind(cutoff_at)
                .execute(&mut *tx)
                .await?
                .rows_affected() as i64;
        let deleted_currency_snapshots =
            sqlx::query("DELETE FROM currency_rate_snapshots WHERE source_observed_at < ?")
                .bind(cutoff_at)
                .execute(&mut *tx)
                .await?
                .rows_affected() as i64;
        let total_deleted = deleted_price_snapshots + deleted_currency_snapshots;
        let message = format!(
            "Deleted {deleted_price_snapshots} price and {deleted_currency_snapshots} currency snapshots before {cutoff_at}"
        );
        insert_log(
            &mut tx,
            None,
            None,
            None,
            "retention_cleanup",
            "completed",
            Some(&message),
        )
        .await?;
        let completed_at =
            sqlx::query_scalar::<_, String>("SELECT strftime('%Y-%m-%dT%H:%M:%fZ', 'now')")
                .fetch_one(&mut *tx)
                .await?;
        tx.commit().await?;
        Ok(RetentionResult {
            deleted_price_snapshots,
            deleted_currency_snapshots,
            total_deleted,
            cutoff_at,
            completed_at,
        })
    }

    #[cfg(test)]
    pub async fn current_price_count(&self) -> Result<i64, AppError> {
        Ok(
            sqlx::query_scalar("SELECT COUNT(*) FROM current_market_prices")
                .fetch_one(&self.pool)
                .await?,
        )
    }

    #[cfg(test)]
    pub async fn price_snapshot_count(&self) -> Result<i64, AppError> {
        Ok(
            sqlx::query_scalar("SELECT COUNT(*) FROM market_price_snapshots")
                .fetch_one(&self.pool)
                .await?,
        )
    }

    #[cfg(test)]
    pub async fn currency_snapshot_count(&self) -> Result<i64, AppError> {
        Ok(
            sqlx::query_scalar("SELECT COUNT(*) FROM currency_rate_snapshots")
                .fetch_one(&self.pool)
                .await?,
        )
    }

    #[cfg(test)]
    pub async fn current_price_observed_at(
        &self,
        item_id: &str,
        league_id: &str,
    ) -> Result<Option<String>, AppError> {
        Ok(sqlx::query_scalar("SELECT observed_at FROM current_market_prices WHERE item_id = ? AND league_id = ? AND source_id = 'poe_ninja'")
            .bind(item_id).bind(league_id).fetch_optional(&self.pool).await?)
    }

    #[cfg(test)]
    pub async fn current_market_items_count(&self) -> Result<i64, AppError> {
        Ok(sqlx::query_scalar("SELECT COUNT(*) FROM market_items")
            .fetch_one(&self.pool)
            .await?)
    }

    #[cfg(test)]
    pub async fn currency_rate_count(&self) -> Result<i64, AppError> {
        Ok(sqlx::query_scalar("SELECT COUNT(*) FROM currency_rates")
            .fetch_one(&self.pool)
            .await?)
    }

    #[cfg(test)]
    pub async fn current_price(
        &self,
        item_id: &str,
        league_id: &str,
    ) -> Result<Option<(f64, Option<i64>)>, AppError> {
        Ok(sqlx::query_as("SELECT primary_value, listing_count FROM current_market_prices WHERE item_id = ? AND league_id = ? AND source_id = 'poe_ninja'")
            .bind(item_id)
            .bind(league_id)
            .fetch_optional(&self.pool)
            .await?)
    }

    #[cfg(test)]
    pub async fn applied_migrations(&self) -> Result<i64, AppError> {
        Ok(
            sqlx::query_scalar::<_, i64>("SELECT COUNT(*) FROM _sqlx_migrations")
                .fetch_one(&self.pool)
                .await?,
        )
    }
}

async fn upsert_item(
    tx: &mut sqlx::Transaction<'_, sqlx::Sqlite>,
    observation: &MarketObservation,
    observed_at: i64,
) -> Result<(), AppError> {
    let merged_metadata = if let Some(incoming) = observation.metadata_json.as_deref() {
        let existing: Option<String> =
            sqlx::query_scalar("SELECT metadata_json FROM market_items WHERE item_id=?")
                .bind(&observation.item_id)
                .fetch_optional(&mut **tx)
                .await?
                .flatten();
        Some(merge_metadata_json(existing.as_deref(), incoming))
    } else {
        None
    };
    sqlx::query(
        "INSERT INTO market_items (item_id, item_name, base_type, category_id, details_id, metadata_json) VALUES (?, ?, ?, ?, ?, ?) \
         ON CONFLICT(item_id) DO UPDATE SET item_name = excluded.item_name, \
         base_type = COALESCE(excluded.base_type, market_items.base_type), \
         details_id = COALESCE(excluded.details_id, market_items.details_id), \
         metadata_json = COALESCE(excluded.metadata_json, market_items.metadata_json), \
         updated_at = CASE WHEN excluded.metadata_json IS NOT NULL THEN strftime('%Y-%m-%dT%H:%M:%fZ', ?,'unixepoch') ELSE market_items.updated_at END",
    )
    .bind(&observation.item_id)
    .bind(&observation.name)
    .bind(&observation.base_type)
    .bind(&observation.category_id)
    .bind(&observation.details_id)
    .bind(merged_metadata)
    .bind(observed_at)
    .execute(&mut **tx)
    .await?;
    if observation.metadata_json.is_some() {
        sqlx::query("UPDATE market_items SET updated_at=strftime('%Y-%m-%dT%H:%M:%fZ', ?,'unixepoch') WHERE item_id=?")
            .bind(observed_at)
            .bind(&observation.item_id)
            .execute(&mut **tx)
            .await?;
    }
    Ok(())
}

fn merge_metadata_json(existing: Option<&str>, incoming: &str) -> String {
    let Ok(mut next) = serde_json::from_str::<serde_json::Value>(incoming) else {
        return existing.unwrap_or(incoming).to_owned();
    };
    if !next.is_object() {
        return existing.unwrap_or(incoming).to_owned();
    }
    if let (Some(previous), Some(next_object)) = (
        existing.and_then(|raw| serde_json::from_str::<serde_json::Value>(raw).ok()),
        next.as_object_mut(),
    ) {
        if let Some(previous_object) = previous.as_object() {
            for (key, value) in previous_object {
                next_object
                    .entry(key.clone())
                    .or_insert_with(|| value.clone());
            }
        }
    }
    serde_json::to_string(&next).unwrap_or_else(|_| incoming.to_owned())
}

#[cfg(test)]
mod item_metadata_merge_tests {
    use super::merge_metadata_json;
    use serde_json::json;

    #[test]
    fn partial_or_absent_metadata_keeps_previously_collected_fields() {
        let merged: serde_json::Value = serde_json::from_str(&merge_metadata_json(
            Some(r#"{"explicitModifiers":[{"text":"old"}],"variant":"A"}"#),
            r#"{"variant":"B"}"#,
        ))
        .unwrap();
        assert_eq!(merged["explicitModifiers"][0]["text"], "old");
        assert_eq!(merged["variant"], "B");
        assert_eq!(json!(merge_metadata_json(None, "{}")), "{}");
    }
}

async fn upsert_current_price(
    tx: &mut sqlx::Transaction<'_, sqlx::Sqlite>,
    job_id: i64,
    league: &League,
    category: &MarketCategory,
    observation: &MarketObservation,
    retrieved_at: i64,
) -> Result<(), AppError> {
    sqlx::query(
        "INSERT INTO current_market_prices (item_id, league_id, source_id, category_id, primary_value, reference_currency, listing_count, observed_at, collection_job_id) \
         VALUES (?, ?, 'poe_ninja', ?, ?, ?, ?, strftime('%Y-%m-%dT%H:%M:%fZ', ?, 'unixepoch'), ?) \
         ON CONFLICT(item_id, league_id, source_id) DO UPDATE SET category_id = excluded.category_id, \
         primary_value = CASE WHEN excluded.observed_at >= current_market_prices.observed_at THEN excluded.primary_value ELSE current_market_prices.primary_value END, \
         reference_currency = CASE WHEN excluded.observed_at >= current_market_prices.observed_at THEN excluded.reference_currency ELSE current_market_prices.reference_currency END, \
         listing_count = CASE WHEN excluded.observed_at >= current_market_prices.observed_at THEN excluded.listing_count ELSE current_market_prices.listing_count END, \
         collection_job_id = CASE WHEN excluded.observed_at >= current_market_prices.observed_at THEN excluded.collection_job_id ELSE current_market_prices.collection_job_id END, \
         observed_at = MAX(current_market_prices.observed_at, excluded.observed_at)",
    )
    .bind(&observation.item_id)
    .bind(&league.id)
    .bind(&category.id)
    .bind(observation.primary_value)
    .bind(&observation.reference_currency)
    .bind(observation.listing_count)
    .bind(retrieved_at)
    .bind(job_id)
    .execute(&mut **tx)
    .await?;
    Ok(())
}

async fn insert_price_snapshot(
    tx: &mut sqlx::Transaction<'_, sqlx::Sqlite>,
    job_id: i64,
    league: &League,
    category: &MarketCategory,
    observation: &MarketObservation,
    observed_at: i64,
) -> Result<(), AppError> {
    sqlx::query(
        "INSERT OR IGNORE INTO market_price_snapshots \
         (item_id, league_id, source_id, category_id, primary_value, reference_currency, listing_count, source_observed_at, collection_job_id) \
         VALUES (?, ?, 'poe_ninja', ?, ?, ?, ?, ?, ?)",
    )
    .bind(&observation.item_id)
    .bind(&league.id)
    .bind(&category.id)
    .bind(observation.primary_value)
    .bind(&observation.reference_currency)
    .bind(observation.listing_count)
    .bind(observed_at)
    .bind(job_id)
    .execute(&mut **tx)
    .await?;
    Ok(())
}

async fn upsert_currency_rate(
    tx: &mut sqlx::Transaction<'_, sqlx::Sqlite>,
    league: &League,
    rate: &CurrencyRateObservation,
    retrieved_at: i64,
) -> Result<(), AppError> {
    sqlx::query(
        "INSERT INTO currency_rates (item_id, league_id, source_id, category_id, currency_id, currency_name, reference_currency, \
         secondary_reference_currency, exchange_rate, primary_value, volume_primary_value, max_volume_currency, max_volume_rate, observed_at) \
         VALUES (?, ?, 'poe_ninja', ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, strftime('%Y-%m-%dT%H:%M:%fZ', ?, 'unixepoch')) \
         ON CONFLICT(currency_id, league_id, source_id, category_id) DO UPDATE SET item_id = excluded.item_id, \
         currency_name = CASE WHEN excluded.observed_at >= currency_rates.observed_at THEN excluded.currency_name ELSE currency_rates.currency_name END, \
         reference_currency = CASE WHEN excluded.observed_at >= currency_rates.observed_at THEN excluded.reference_currency ELSE currency_rates.reference_currency END, \
         secondary_reference_currency = CASE WHEN excluded.observed_at >= currency_rates.observed_at THEN excluded.secondary_reference_currency ELSE currency_rates.secondary_reference_currency END, \
         exchange_rate = CASE WHEN excluded.observed_at >= currency_rates.observed_at THEN excluded.exchange_rate ELSE currency_rates.exchange_rate END, \
         primary_value = CASE WHEN excluded.observed_at >= currency_rates.observed_at THEN excluded.primary_value ELSE currency_rates.primary_value END, \
         volume_primary_value = CASE WHEN excluded.observed_at >= currency_rates.observed_at THEN excluded.volume_primary_value ELSE currency_rates.volume_primary_value END, \
         max_volume_currency = CASE WHEN excluded.observed_at >= currency_rates.observed_at THEN excluded.max_volume_currency ELSE currency_rates.max_volume_currency END, \
         max_volume_rate = CASE WHEN excluded.observed_at >= currency_rates.observed_at THEN excluded.max_volume_rate ELSE currency_rates.max_volume_rate END, \
         observed_at = MAX(currency_rates.observed_at, excluded.observed_at)",
    )
    .bind(&rate.item_id)
    .bind(&league.id)
    .bind(&rate.category_id)
    .bind(&rate.currency_id)
    .bind(&rate.currency_name)
    .bind(&rate.reference_currency)
    .bind(&rate.secondary_reference_currency)
    .bind(rate.exchange_rate)
    .bind(rate.primary_value)
    .bind(rate.volume_primary_value)
    .bind(&rate.max_volume_currency)
    .bind(rate.max_volume_rate)
    .bind(retrieved_at)
    .execute(&mut **tx)
    .await?;
    Ok(())
}

async fn insert_currency_snapshot(
    tx: &mut sqlx::Transaction<'_, sqlx::Sqlite>,
    job_id: i64,
    league: &League,
    rate: &CurrencyRateObservation,
    observed_at: i64,
) -> Result<(), AppError> {
    sqlx::query(
        "INSERT OR IGNORE INTO currency_rate_snapshots \
         (currency_id, currency_name, item_id, league_id, source_id, category_id, reference_currency, \
          secondary_reference_currency, exchange_rate, primary_value, volume_primary_value, max_volume_currency, max_volume_rate, source_observed_at, collection_job_id) \
         VALUES (?, ?, ?, ?, 'poe_ninja', ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
    )
    .bind(&rate.currency_id)
    .bind(&rate.currency_name)
    .bind(&rate.item_id)
    .bind(&league.id)
    .bind(&rate.category_id)
    .bind(&rate.reference_currency)
    .bind(&rate.secondary_reference_currency)
    .bind(rate.exchange_rate)
    .bind(rate.primary_value)
    .bind(rate.volume_primary_value)
    .bind(&rate.max_volume_currency)
    .bind(rate.max_volume_rate)
    .bind(observed_at)
    .bind(job_id)
    .execute(&mut **tx)
    .await?;
    Ok(())
}

async fn insert_log(
    tx: &mut sqlx::Transaction<'_, sqlx::Sqlite>,
    job_id: Option<i64>,
    league_id: Option<&str>,
    category_id: Option<&str>,
    event_type: &str,
    status: &str,
    message: Option<&str>,
) -> Result<(), AppError> {
    sqlx::query(
        "INSERT INTO collection_logs (job_id, league_id, category_id, event_type, status, diagnostic_message) VALUES (?, ?, ?, ?, ?, ?)",
    )
    .bind(job_id)
    .bind(league_id)
    .bind(category_id)
    .bind(event_type)
    .bind(status)
    .bind(message)
    .execute(&mut **tx)
    .await?;
    Ok(())
}

async fn retention_cutoff(
    pool: &SqlitePool,
    policy: &RetentionPolicy,
) -> Result<Option<i64>, AppError> {
    if policy.unit == "unlimited" {
        return Ok(None);
    }
    if !(1..=3650).contains(&policy.amount)
        || !matches!(policy.unit.as_str(), "days" | "months" | "years")
    {
        return Err(AppError::InvalidSetting(
            "invalid historical retention policy".into(),
        ));
    }
    let modifier = format!("-{} {}", policy.amount, policy.unit);
    Ok(
        sqlx::query_scalar::<_, Option<i64>>("SELECT CAST(strftime('%s', 'now', ?) AS INTEGER)")
            .bind(modifier)
            .fetch_one(pool)
            .await?,
    )
}
