use crate::{db::Database, error::AppError};

use super::model::{
    AnalyticsCurrencyCandidate, AnalyticsItemCandidate, AnalyticsStatus, AverageMetric,
    CurrencyAnalytics, CurrencyHistoryRecord as CurrencyRecord, DataQuality, ItemAnalytics,
    PriceHistoryRecord as PriceRecord, PricePoint, PriceWindowMetric, RetentionPreview,
    VolatilityMetric,
};

const MAX_ANALYTICS_OBSERVATIONS: u32 = 10_000;
const MAX_CHART_POINTS: usize = 1_000;
const STALE_AFTER_SECONDS: i64 = 24 * 60 * 60;
const DAY_SECONDS: i64 = 24 * 60 * 60;

#[derive(Clone)]
pub struct AnalyticsService {
    database: Database,
}

impl AnalyticsService {
    pub fn new(database: Database) -> Self {
        Self { database }
    }

    pub async fn items(
        &self,
        league_id: &str,
        category_id: &str,
        search: &str,
        limit: u32,
    ) -> Result<Vec<AnalyticsItemCandidate>, AppError> {
        self.database
            .analytics_items(league_id, category_id, search, limit)
            .await
    }

    pub async fn currencies(
        &self,
        league_id: &str,
        category_id: &str,
        search: &str,
        limit: u32,
    ) -> Result<Vec<AnalyticsCurrencyCandidate>, AppError> {
        self.database
            .analytics_currencies(league_id, category_id, search, limit)
            .await
    }

    pub async fn item_analytics(
        &self,
        item_id: &str,
        league_id: &str,
        category_id: &str,
        chart_days: u32,
        configurable_average_days: u32,
    ) -> Result<ItemAnalytics, AppError> {
        let mut records = self
            .database
            .price_history_records(
                item_id,
                league_id,
                Some(category_id),
                None,
                None,
                MAX_ANALYTICS_OBSERVATIONS,
                0,
            )
            .await?;
        records.reverse();
        Ok(calculate_item(
            item_id,
            &records,
            chart_days.clamp(1, 3650),
            configurable_average_days.clamp(1, 3650),
            now_seconds(),
        ))
    }

    pub async fn currency_analytics(
        &self,
        currency_id: &str,
        league_id: &str,
        category_id: &str,
        chart_days: u32,
        rolling_average_days: u32,
    ) -> Result<CurrencyAnalytics, AppError> {
        let mut records = self
            .database
            .currency_history_records(
                currency_id,
                league_id,
                Some(category_id),
                None,
                None,
                MAX_ANALYTICS_OBSERVATIONS,
                0,
            )
            .await?;
        records.reverse();
        Ok(calculate_currency(
            currency_id,
            &records,
            chart_days.clamp(1, 3650),
            rolling_average_days.clamp(1, 3650),
            now_seconds(),
        ))
    }

    pub async fn retention_preview(&self) -> Result<RetentionPreview, AppError> {
        self.database.retention_preview().await
    }
}

pub(super) fn calculate_item(
    item_id: &str,
    records: &[PriceRecord],
    chart_days: u32,
    configurable_average_days: u32,
    now: i64,
) -> ItemAnalytics {
    let mut observations = records
        .iter()
        .filter(|row| row.primary_value.is_finite() && row.primary_value >= 0.0)
        .map(|row| (row.source_observed_at, row.primary_value))
        .collect::<Vec<_>>();
    observations.sort_by_key(|point| point.0);
    let latest = records.iter().max_by_key(|row| row.source_observed_at);
    let item_name = latest
        .map(|row| row.item_name.clone())
        .unwrap_or_else(|| item_id.to_owned());
    let latest_point = observations.last().copied();
    let previous = observations.iter().rev().nth(1).copied();
    let chart_cutoff =
        latest_point.map(|(at, _)| at.saturating_sub(i64::from(chart_days) * DAY_SECONDS));
    let avg7 = rolling_averages(&observations, 7);
    let avg30 = rolling_averages(&observations, 30);
    let history_start = chart_cutoff.unwrap_or(i64::MIN);
    let history = observations
        .iter()
        .enumerate()
        .filter(|(_, (at, _))| *at >= history_start)
        .collect::<Vec<_>>();
    let skip = history.len().saturating_sub(MAX_CHART_POINTS);
    let history = history
        .into_iter()
        .skip(skip)
        .map(|(index, (observed_at, value))| PricePoint {
            observed_at: *observed_at,
            value: *value,
            average_7_day: avg7[index],
            average_30_day: avg30[index],
        })
        .collect::<Vec<_>>();

    let latest_at = latest_point.map(|point| point.0);
    let (quality_status, count, window_start, source_id, category_id) = quality_fields(
        records.len(),
        latest_at,
        observations.first().map(|p| p.0),
        latest.map(|r| r.source_id.as_str()),
        latest.map(|r| r.category_id.as_str()),
        now,
    );
    let quality = DataQuality {
        source_id: source_id.map(str::to_owned),
        league_id: latest.map(|r| r.league_id.clone()).unwrap_or_default(),
        category_id: category_id.map(str::to_owned),
        latest_observation_at: latest_at,
        observation_count: count,
        measurement_window_start: window_start,
        measurement_window_end: latest_at,
        status: quality_status,
    };
    let latest_value = latest_point.map(|p| p.1);
    let current_change = change(latest_value, previous.map(|p| p.1));
    let seven_day = window_metric(&observations, 7);
    let thirty_day = window_metric(&observations, 30);
    let daily_average = average_metric(&observations, 1, "24-hour observation-sample average");
    let seven_day_average = average_metric(&observations, 7, "7-day observation-sample average");
    let thirty_day_average = average_metric(&observations, 30, "30-day observation-sample average");
    let configurable_average = average_metric(
        &observations,
        configurable_average_days,
        "configurable observation-sample average",
    );
    let volatility = volatility_metric(&observations, 30, now, latest_at);

    ItemAnalytics {
        item_id: item_id.to_owned(),
        item_name,
        latest_value,
        previous_value: previous.map(|p| p.1),
        absolute_change: current_change.0,
        percentage_change: current_change.1,
        seven_day,
        thirty_day,
        daily_average,
        seven_day_average,
        thirty_day_average,
        configurable_average,
        volatility,
        data_quality: quality,
        current_listing_count: latest.and_then(|r| r.listing_count),
        reference_currency: latest.and_then(|r| r.reference_currency.clone()),
        history,
    }
}

pub(super) fn calculate_currency(
    currency_id: &str,
    records: &[CurrencyRecord],
    chart_days: u32,
    rolling_average_days: u32,
    now: i64,
) -> CurrencyAnalytics {
    let latest = records.iter().max_by_key(|row| row.source_observed_at);
    let name = latest
        .map(|r| r.currency_name.clone())
        .unwrap_or_else(|| currency_id.to_owned());
    let mut observations = records
        .iter()
        .filter_map(|row| {
            row.exchange_rate
                .filter(|value| value.is_finite() && *value >= 0.0)
                .map(|value| (row.source_observed_at, value))
        })
        .collect::<Vec<_>>();
    observations.sort_by_key(|point| point.0);
    let latest_point = observations.last().copied();
    let latest_valid_record = latest_point.and_then(|(observed_at, _)| {
        records.iter().find(|row| {
            row.source_observed_at == observed_at
                && row
                    .exchange_rate
                    .is_some_and(|rate| rate.is_finite() && rate >= 0.0)
        })
    });
    let previous = observations.iter().rev().nth(1).copied();
    let avg = rolling_averages(&observations, rolling_average_days);
    let chart_cutoff =
        latest_point.map(|(at, _)| at.saturating_sub(i64::from(chart_days) * DAY_SECONDS));
    let visible = observations
        .iter()
        .enumerate()
        .filter(|(_, (at, _))| *at >= chart_cutoff.unwrap_or(i64::MIN))
        .collect::<Vec<_>>();
    let skip = visible.len().saturating_sub(MAX_CHART_POINTS);
    let history = visible
        .into_iter()
        .skip(skip)
        .map(|(index, (observed_at, value))| PricePoint {
            observed_at: *observed_at,
            value: *value,
            average_7_day: None,
            average_30_day: avg[index],
        })
        .collect::<Vec<_>>();
    let latest_valid_observation_at = latest_point.map(|(observed_at, _)| observed_at);
    let (status, count, window_start, source_id, category_id) = quality_fields(
        observations.len(),
        latest_valid_observation_at,
        observations.first().map(|p| p.0),
        latest_valid_record.map(|r| r.source_id.as_str()),
        latest_valid_record.map(|r| r.category_id.as_str()),
        now,
    );
    let data_quality = DataQuality {
        source_id: source_id.map(str::to_owned),
        league_id: latest_valid_record
            .or(latest)
            .map(|r| r.league_id.clone())
            .unwrap_or_default(),
        category_id: category_id.map(str::to_owned),
        latest_observation_at: latest_valid_observation_at,
        observation_count: count,
        measurement_window_start: window_start,
        measurement_window_end: latest_valid_observation_at,
        status,
    };
    let current_change = change(latest_point.map(|p| p.1), previous.map(|p| p.1));
    CurrencyAnalytics {
        currency_id: currency_id.to_owned(),
        currency_name: name,
        latest_exchange_rate: latest
            .and_then(|r| r.exchange_rate)
            .filter(|rate| rate.is_finite() && *rate >= 0.0),
        latest_primary_value: latest.map(|r| r.primary_value),
        latest_volume_primary_value: latest.and_then(|r| r.volume_primary_value),
        latest_max_volume_currency: latest.and_then(|r| r.max_volume_currency.clone()),
        latest_max_volume_rate: latest.and_then(|r| r.max_volume_rate),
        absolute_change: current_change.0,
        percentage_change: current_change.1,
        seven_day: window_metric(&observations, 7),
        thirty_day: window_metric(&observations, 30),
        rolling_average: average_metric(
            &observations,
            rolling_average_days,
            "observation-sample exchange-rate average",
        ),
        volatility: volatility_metric(&observations, 30, now, latest_valid_observation_at),
        data_quality,
        history,
    }
}

fn quality_fields<'a>(
    row_count: usize,
    latest: Option<i64>,
    window_start: Option<i64>,
    source_id: Option<&'a str>,
    category_id: Option<&'a str>,
    now: i64,
) -> (
    AnalyticsStatus,
    usize,
    Option<i64>,
    Option<&'a str>,
    Option<&'a str>,
) {
    let status = match latest {
        None => AnalyticsStatus::UnavailableSourceData,
        Some(at) if now.saturating_sub(at) > STALE_AFTER_SECONDS => AnalyticsStatus::Stale,
        Some(_) if row_count < 2 => AnalyticsStatus::InsufficientObservations,
        Some(_) => AnalyticsStatus::Available,
    };
    (status, row_count, window_start, source_id, category_id)
}

fn change(latest: Option<f64>, baseline: Option<f64>) -> (Option<f64>, Option<f64>) {
    let absolute = latest
        .zip(baseline)
        .map(|(current, previous)| current - previous);
    let percentage = absolute
        .zip(baseline)
        .and_then(|(delta, previous)| (previous != 0.0).then_some(delta / previous * 100.0));
    (absolute, percentage)
}

fn window_metric(observations: &[(i64, f64)], days: u32) -> PriceWindowMetric {
    let Some((latest_at, latest_value)) = observations.last().copied() else {
        return PriceWindowMetric {
            window_days: days,
            baseline_value: None,
            absolute_change: None,
            percentage_change: None,
            baseline_observed_at: None,
            status: AnalyticsStatus::UnavailableSourceData,
        };
    };
    let cutoff = latest_at.saturating_sub(i64::from(days) * DAY_SECONDS);
    let baseline = observations
        .iter()
        .rev()
        .find(|(at, _)| *at <= cutoff)
        .copied();
    let (absolute_change, percentage_change) = change(Some(latest_value), baseline.map(|p| p.1));
    PriceWindowMetric {
        window_days: days,
        baseline_value: baseline.map(|point| point.1),
        absolute_change,
        percentage_change,
        baseline_observed_at: baseline.map(|point| point.0),
        status: if baseline.is_some() {
            AnalyticsStatus::Available
        } else {
            AnalyticsStatus::InsufficientObservations
        },
    }
}

fn average_metric(observations: &[(i64, f64)], days: u32, label: &str) -> AverageMetric {
    let Some((latest_at, _)) = observations.last().copied() else {
        return AverageMetric {
            value: None,
            observation_count: 0,
            window_days: days,
            label: label.into(),
            status: AnalyticsStatus::UnavailableSourceData,
        };
    };
    let cutoff = latest_at.saturating_sub(i64::from(days) * DAY_SECONDS);
    let samples = observations
        .iter()
        .filter(|(at, value)| *at >= cutoff && value.is_finite() && *value >= 0.0)
        .map(|(_, value)| *value)
        .collect::<Vec<_>>();
    let value = (!samples.is_empty()).then(|| samples.iter().sum::<f64>() / samples.len() as f64);
    AverageMetric {
        value,
        observation_count: samples.len(),
        window_days: days,
        label: label.into(),
        status: if value.is_some() {
            AnalyticsStatus::Available
        } else {
            AnalyticsStatus::InsufficientObservations
        },
    }
}

fn rolling_averages(observations: &[(i64, f64)], days: u32) -> Vec<Option<f64>> {
    let mut result = Vec::with_capacity(observations.len());
    let mut first = 0usize;
    let mut sum = 0.0;
    for (index, (at, value)) in observations.iter().enumerate() {
        sum += value;
        let cutoff = at.saturating_sub(i64::from(days) * DAY_SECONDS);
        while first < index && observations[first].0 < cutoff {
            sum -= observations[first].1;
            first += 1;
        }
        result.push((first <= index).then(|| sum / (index - first + 1) as f64));
    }
    result
}

fn volatility_metric(
    observations: &[(i64, f64)],
    days: u32,
    now: i64,
    latest_at: Option<i64>,
) -> VolatilityMetric {
    let Some((latest_time, _)) = observations.last().copied() else {
        return VolatilityMetric {
            value: None,
            observation_count: 0,
            return_count: 0,
            window_days: days,
            label: "observed-step volatility",
            annualized: false,
            status: AnalyticsStatus::UnavailableSourceData,
        };
    };
    let cutoff = latest_time.saturating_sub(i64::from(days) * DAY_SECONDS);
    let valid = observations
        .iter()
        .filter(|(at, value)| *at >= cutoff && value.is_finite() && *value > 0.0)
        .map(|(_, value)| *value)
        .collect::<Vec<_>>();
    let returns = valid
        .windows(2)
        .map(|pair| (pair[1] / pair[0]).ln())
        .collect::<Vec<_>>();
    let value = (valid.len() >= 3).then(|| {
        let mean = returns.iter().sum::<f64>() / returns.len() as f64;
        let variance = returns
            .iter()
            .map(|value| (value - mean).powi(2))
            .sum::<f64>()
            / (returns.len() - 1) as f64;
        variance.sqrt()
    });
    let status = if latest_at.is_some_and(|at| now.saturating_sub(at) > STALE_AFTER_SECONDS) {
        AnalyticsStatus::Stale
    } else if value.is_some() {
        AnalyticsStatus::Available
    } else {
        AnalyticsStatus::InsufficientObservations
    };
    VolatilityMetric {
        value,
        observation_count: valid.len(),
        return_count: returns.len(),
        window_days: days,
        label: "observed-step volatility",
        annualized: false,
        status,
    }
}

fn now_seconds() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs() as i64
}
