use std::time::{SystemTime, UNIX_EPOCH};

use serde::Serialize;

use crate::{
    analytics::{AnalyticsService, AnalyticsStatus, CurrencyAnalytics},
    db::{CollectionJobSummary, DataSourceHealth, Database},
    error::AppError,
};

const STALE_SECONDS: i64 = 24 * 60 * 60;
const VALID_RATE_PREDICATE: &str = "typeof(exchange_rate) IN ('integer','real') AND exchange_rate > 0 AND exchange_rate <= 1.7976931348623157e308";

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DashboardSummary {
    pub league_id: String,
    pub item_count: i64,
    pub stash_category_count: i64,
    pub latest_item_observation_at: Option<i64>,
    pub valid_currency_rate_count: i64,
    pub currency_category_count: i64,
    pub latest_currency_observation_at: Option<i64>,
    pub price_snapshot_count: i64,
    pub currency_snapshot_count: i64,
    pub historical_item_count: i64,
    pub latest_observation_at: Option<i64>,
    pub observation_age_seconds: Option<i64>,
    pub freshness: AnalyticsStatus,
    pub source: DataSourceHealth,
    pub latest_job: Option<CollectionJobSummary>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DashboardActivity {
    pub day: String,
    pub price_snapshots: i64,
    pub currency_snapshots: i64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MarketMover {
    pub item_id: String,
    pub item_name: String,
    pub base_type: Option<String>,
    pub category_id: String,
    pub current_value: f64,
    pub baseline_value: f64,
    pub absolute_change: f64,
    pub percentage_change: f64,
    pub reference_currency: String,
    pub listing_count: Option<i64>,
    pub observed_at: i64,
    pub baseline_observed_at: i64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DashboardMovers {
    pub league_id: String,
    pub window_days: u32,
    pub increases: Vec<MarketMover>,
    pub decreases: Vec<MarketMover>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DashboardCurrency {
    pub category_id: String,
    pub current_exchange_rate: Option<f64>,
    pub reference_currency: String,
    pub current_primary_value: f64,
    pub current_volume_primary_value: Option<f64>,
    pub current_max_volume_currency: Option<String>,
    pub current_max_volume_rate: Option<f64>,
    pub observed_at: i64,
    pub analytics: CurrencyAnalytics,
}

#[derive(Clone)]
pub struct DashboardService {
    database: Database,
}

impl DashboardService {
    pub fn new(database: Database) -> Self {
        Self { database }
    }

    pub async fn summary(&self, league_id: &str) -> Result<DashboardSummary, AppError> {
        validate_league_id(league_id)?;
        let exists: bool =
            sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM leagues WHERE league_id = ?)")
                .bind(league_id)
                .fetch_one(&self.database.pool)
                .await?;
        if !exists {
            return Err(AppError::InvalidSetting("unknown league identifier".into()));
        }

        let item_count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM current_market_prices WHERE league_id = ? AND category_id IN (SELECT category_id FROM market_categories WHERE collection_type='stash')")
            .bind(league_id).fetch_one(&self.database.pool).await?;
        let stash_category_count: i64 = sqlx::query_scalar("SELECT COUNT(DISTINCT p.category_id) FROM current_market_prices p JOIN market_categories c ON c.category_id=p.category_id WHERE p.league_id=? AND c.collection_type='stash' AND c.enabled=1")
            .bind(league_id).fetch_one(&self.database.pool).await?;
        let latest_item_observation_at: Option<i64> = sqlx::query_scalar("SELECT MAX(CAST(strftime('%s', observed_at) AS INTEGER)) FROM current_market_prices WHERE league_id = ? AND category_id IN (SELECT category_id FROM market_categories WHERE collection_type='stash')")
            .bind(league_id).fetch_one(&self.database.pool).await?;

        let valid_currency_rate_count: i64 = sqlx::query_scalar(&format!(
            "SELECT COUNT(*) FROM currency_rates WHERE league_id=? AND {VALID_RATE_PREDICATE}"
        ))
        .bind(league_id)
        .fetch_one(&self.database.pool)
        .await?;
        let currency_category_count: i64 = sqlx::query_scalar(&format!("SELECT COUNT(DISTINCT category_id) FROM currency_rates WHERE league_id=? AND {VALID_RATE_PREDICATE}"))
            .bind(league_id).fetch_one(&self.database.pool).await?;
        let latest_currency_observation_at: Option<i64> = sqlx::query_scalar(&format!("SELECT MAX(CAST(strftime('%s', observed_at) AS INTEGER)) FROM currency_rates WHERE league_id=? AND {VALID_RATE_PREDICATE}"))
            .bind(league_id).fetch_one(&self.database.pool).await?;
        let price_snapshot_count: i64 =
            sqlx::query_scalar("SELECT COUNT(*) FROM market_price_snapshots WHERE league_id=?")
                .bind(league_id)
                .fetch_one(&self.database.pool)
                .await?;
        let currency_snapshot_count: i64 =
            sqlx::query_scalar("SELECT COUNT(*) FROM currency_rate_snapshots WHERE league_id=?")
                .bind(league_id)
                .fetch_one(&self.database.pool)
                .await?;
        let historical_item_count: i64 = sqlx::query_scalar(
            "SELECT COUNT(DISTINCT item_id) FROM market_price_snapshots WHERE league_id=?",
        )
        .bind(league_id)
        .fetch_one(&self.database.pool)
        .await?;

        let latest_observation_at =
            match (latest_item_observation_at, latest_currency_observation_at) {
                (Some(items), Some(currencies)) => Some(items.max(currencies)),
                (Some(at), None) | (None, Some(at)) => Some(at),
                (None, None) => None,
            };
        let now = now_seconds();
        let observation_age_seconds = latest_observation_at.map(|at| now.saturating_sub(at).max(0));
        let snapshot_count = price_snapshot_count.saturating_add(currency_snapshot_count);
        let freshness = match (latest_observation_at, observation_age_seconds) {
            (None, _) => AnalyticsStatus::UnavailableSourceData,
            (Some(_), Some(age)) if age > STALE_SECONDS => AnalyticsStatus::Stale,
            (Some(_), _) if snapshot_count < 2 => AnalyticsStatus::InsufficientObservations,
            _ => AnalyticsStatus::Available,
        };

        let status = self.database.collection_status().await?;
        let latest_job = status
            .jobs
            .iter()
            .find(|job| job.league_id.as_deref() == Some(league_id))
            .cloned();
        Ok(DashboardSummary {
            league_id: league_id.into(),
            item_count,
            stash_category_count,
            latest_item_observation_at,
            valid_currency_rate_count,
            currency_category_count,
            latest_currency_observation_at,
            price_snapshot_count,
            currency_snapshot_count,
            historical_item_count,
            latest_observation_at,
            observation_age_seconds,
            freshness,
            source: status.source,
            latest_job,
        })
    }

    pub async fn activity(
        &self,
        league_id: &str,
        days: u32,
    ) -> Result<Vec<DashboardActivity>, AppError> {
        validate_league_id(league_id)?;
        let days = if days >= 30 { 30 } else { 7 };
        let start = now_seconds().saturating_sub(i64::from(days) * 86_400);
        let rows = sqlx::query_as::<_, (String, i64, i64)>(
            "SELECT day, SUM(price_count), SUM(currency_count) FROM (
                SELECT date(source_observed_at, 'unixepoch') AS day, COUNT(*) AS price_count, 0 AS currency_count
                FROM market_price_snapshots WHERE league_id=? AND source_observed_at>=? GROUP BY day
                UNION ALL
                SELECT date(source_observed_at, 'unixepoch') AS day, 0 AS price_count, COUNT(*) AS currency_count
                FROM currency_rate_snapshots WHERE league_id=? AND source_observed_at>=? GROUP BY day
            ) GROUP BY day ORDER BY day")
            .bind(league_id).bind(start).bind(league_id).bind(start)
            .fetch_all(&self.database.pool).await?;
        let mut counts = std::collections::HashMap::with_capacity(rows.len());
        for (day, prices, currencies) in rows {
            counts.insert(day, (prices, currencies));
        }

        let start_day: String = sqlx::query_scalar("SELECT date('now', printf('-%d days', ?))")
            .bind(days - 1)
            .fetch_one(&self.database.pool)
            .await?;
        let mut output = Vec::with_capacity(days as usize);
        for offset in 0..days {
            let day: String = sqlx::query_scalar("SELECT date(?, printf('+%d days', ?))")
                .bind(&start_day)
                .bind(offset)
                .fetch_one(&self.database.pool)
                .await?;
            let (price_snapshots, currency_snapshots) = counts.remove(&day).unwrap_or_default();
            output.push(DashboardActivity {
                day,
                price_snapshots,
                currency_snapshots,
            });
        }
        Ok(output)
    }

    pub async fn movers(
        &self,
        league_id: &str,
        window_days: u32,
    ) -> Result<DashboardMovers, AppError> {
        validate_league_id(league_id)?;
        let window_days = if window_days == 30 { 30 } else { 7 };
        let now = now_seconds();
        let cutoff = now.saturating_sub(i64::from(window_days) * 86_400);
        let increases = self.mover_direction(league_id, cutoff, now, true).await?;
        let decreases = self.mover_direction(league_id, cutoff, now, false).await?;
        Ok(DashboardMovers {
            league_id: league_id.into(),
            window_days,
            increases,
            decreases,
        })
    }

    async fn mover_direction(
        &self,
        league_id: &str,
        cutoff: i64,
        now: i64,
        increases: bool,
    ) -> Result<Vec<MarketMover>, AppError> {
        let order = if increases { "DESC" } else { "ASC" };
        let comparison = if increases { ">" } else { "<" };
        let sql = format!("WITH candidates AS (
            SELECT p.item_id, i.item_name, i.base_type, p.category_id, p.primary_value AS current_value,
                p.reference_currency, p.listing_count, CAST(strftime('%s', p.observed_at) AS INTEGER) AS observed_at,
                b.primary_value AS baseline_value, b.source_observed_at AS baseline_observed_at
            FROM current_market_prices p JOIN market_items i ON i.item_id=p.item_id
            JOIN market_categories c ON c.category_id=p.category_id AND c.collection_type='stash'
            JOIN market_price_snapshots b ON b.snapshot_id=(
                SELECT s.snapshot_id FROM market_price_snapshots s
                WHERE s.item_id=p.item_id AND s.league_id=p.league_id AND s.source_id=p.source_id
                    AND s.category_id=p.category_id AND s.reference_currency=p.reference_currency
                    AND s.source_observed_at<=? AND s.source_observed_at>=?
                ORDER BY s.source_observed_at DESC, s.snapshot_id DESC LIMIT 1)
            WHERE p.league_id=? AND p.reference_currency IS NOT NULL
                AND CAST(strftime('%s', p.observed_at) AS INTEGER)>?
                AND CAST(strftime('%s', p.observed_at) AS INTEGER)<=?
                AND b.primary_value>0 AND CAST(strftime('%s', p.observed_at) AS INTEGER)>b.source_observed_at
        ) SELECT item_id,item_name,base_type,category_id,current_value,baseline_value,
            current_value-baseline_value AS absolute_change,
            ((current_value-baseline_value)/baseline_value)*100.0 AS percentage_change,
            reference_currency,listing_count,observed_at,baseline_observed_at
            FROM candidates WHERE (current_value-baseline_value) {} 0
            ORDER BY percentage_change {}, item_id ASC LIMIT 5", comparison, order);
        let rows = sqlx::query_as::<
            _,
            (
                String,
                String,
                Option<String>,
                String,
                f64,
                f64,
                f64,
                f64,
                String,
                Option<i64>,
                i64,
                i64,
            ),
        >(&sql)
        .bind(cutoff)
        .bind(cutoff.saturating_sub(STALE_SECONDS))
        .bind(league_id)
        .bind(cutoff)
        .bind(now)
        .fetch_all(&self.database.pool)
        .await?;
        Ok(rows
            .into_iter()
            .map(
                |(
                    item_id,
                    item_name,
                    base_type,
                    category_id,
                    current_value,
                    baseline_value,
                    absolute_change,
                    percentage_change,
                    reference_currency,
                    listing_count,
                    observed_at,
                    baseline_observed_at,
                )| MarketMover {
                    item_id,
                    item_name,
                    base_type,
                    category_id,
                    current_value,
                    baseline_value,
                    absolute_change,
                    percentage_change,
                    reference_currency,
                    listing_count,
                    observed_at,
                    baseline_observed_at,
                },
            )
            .collect())
    }

    pub async fn currency_summary(
        &self,
        league_id: &str,
    ) -> Result<Vec<DashboardCurrency>, AppError> {
        validate_league_id(league_id)?;
        let mut rows = sqlx::query_as::<_, (String, String, String, Option<f64>, String, f64, Option<f64>, Option<String>, Option<f64>, i64)>(&format!("SELECT currency_id,currency_name,category_id,exchange_rate,reference_currency,primary_value,volume_primary_value,max_volume_currency,max_volume_rate,CAST(strftime('%s',observed_at) AS INTEGER) FROM currency_rates WHERE league_id=? AND {VALID_RATE_PREDICATE} ORDER BY COALESCE(volume_primary_value,0) DESC, currency_name LIMIT 48"))
            .bind(league_id).fetch_all(&self.database.pool).await?;
        let mut seen = std::collections::HashSet::new();
        rows.retain(|row| seen.insert((row.0.clone(), row.2.clone())));
        rows.truncate(12);
        let analytics = AnalyticsService::new(self.database.clone());
        let mut output = Vec::with_capacity(rows.len());
        for (
            currency_id,
            _currency_name,
            category_id,
            current_exchange_rate,
            reference_currency,
            current_primary_value,
            current_volume_primary_value,
            current_max_volume_currency,
            current_max_volume_rate,
            observed_at,
        ) in rows
        {
            output.push(DashboardCurrency {
                category_id: category_id.clone(),
                current_exchange_rate,
                reference_currency,
                current_primary_value,
                current_volume_primary_value,
                current_max_volume_currency,
                current_max_volume_rate,
                observed_at,
                analytics: analytics
                    .currency_analytics(&currency_id, league_id, &category_id, 7, 7)
                    .await?,
            });
        }
        Ok(output)
    }
}

fn validate_league_id(league_id: &str) -> Result<(), AppError> {
    if league_id.trim().is_empty() || league_id.len() > 200 || league_id.contains('\0') {
        return Err(AppError::InvalidSetting("invalid league identifier".into()));
    }
    Ok(())
}

fn now_seconds() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs() as i64
}
