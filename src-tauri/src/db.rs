use std::{path::Path, time::Duration};

use serde::Serialize;
use sqlx::{
    sqlite::{SqliteConnectOptions, SqliteJournalMode},
    SqlitePool,
};

use crate::{
    error::AppError,
    sources::{CurrencyRateObservation, League, MarketCategory, MarketObservation, MarketOverview},
};

#[cfg(test)]
pub(crate) static MIGRATOR: sqlx::migrate::Migrator = sqlx::migrate!();
#[cfg(not(test))]
static MIGRATOR: sqlx::migrate::Migrator = sqlx::migrate!();

#[derive(Clone)]
pub struct Database {
    pool: SqlitePool,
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
    ) -> Result<i64, AppError> {
        let mut tx = self.pool.begin().await?;
        for observation in &overview.observations {
            upsert_item(&mut tx, observation).await?;
            if category.collection_type == "stash" {
                upsert_current_price(
                    &mut tx,
                    league,
                    category,
                    observation,
                    overview.retrieved_at,
                )
                .await?;
            }
        }
        for rate in &overview.currency_rates {
            upsert_currency_rate(&mut tx, league, rate, overview.retrieved_at).await?;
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

    #[cfg(test)]
    pub async fn current_price_count(&self) -> Result<i64, AppError> {
        Ok(
            sqlx::query_scalar("SELECT COUNT(*) FROM current_market_prices")
                .fetch_one(&self.pool)
                .await?,
        )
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
) -> Result<(), AppError> {
    sqlx::query(
        "INSERT INTO market_items (item_id, item_name, base_type, category_id, details_id, metadata_json) VALUES (?, ?, ?, ?, ?, ?) \
         ON CONFLICT(item_id) DO UPDATE SET item_name = excluded.item_name, \
         base_type = COALESCE(excluded.base_type, market_items.base_type), \
         details_id = COALESCE(excluded.details_id, market_items.details_id), \
         metadata_json = COALESCE(excluded.metadata_json, market_items.metadata_json), \
         updated_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now')",
    )
    .bind(&observation.item_id)
    .bind(&observation.name)
    .bind(&observation.base_type)
    .bind(&observation.category_id)
    .bind(&observation.details_id)
    .bind(&observation.metadata_json)
    .execute(&mut **tx)
    .await?;
    Ok(())
}

async fn upsert_current_price(
    tx: &mut sqlx::Transaction<'_, sqlx::Sqlite>,
    league: &League,
    category: &MarketCategory,
    observation: &MarketObservation,
    retrieved_at: i64,
) -> Result<(), AppError> {
    sqlx::query(
        "INSERT INTO current_market_prices (item_id, league_id, source_id, category_id, primary_value, reference_currency, listing_count, observed_at) \
         VALUES (?, ?, 'poe_ninja', ?, ?, ?, ?, strftime('%Y-%m-%dT%H:%M:%fZ', ?, 'unixepoch')) \
         ON CONFLICT(item_id, league_id, source_id) DO UPDATE SET category_id = excluded.category_id, \
         primary_value = excluded.primary_value, reference_currency = excluded.reference_currency, \
         listing_count = excluded.listing_count, observed_at = excluded.observed_at",
    )
    .bind(&observation.item_id)
    .bind(&league.id)
    .bind(&category.id)
    .bind(observation.primary_value)
    .bind(&observation.reference_currency)
    .bind(observation.listing_count)
    .bind(retrieved_at)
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
         currency_name = excluded.currency_name, reference_currency = excluded.reference_currency, \
         secondary_reference_currency = excluded.secondary_reference_currency, exchange_rate = excluded.exchange_rate, \
         primary_value = excluded.primary_value, volume_primary_value = excluded.volume_primary_value, \
         max_volume_currency = excluded.max_volume_currency, max_volume_rate = excluded.max_volume_rate, observed_at = excluded.observed_at",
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
