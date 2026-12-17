use serde::Serialize;

#[derive(Debug, Clone, Copy, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum AnalyticsStatus {
    Available,
    Stale,
    InsufficientObservations,
    UnavailableSourceData,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PriceHistoryRecord {
    pub snapshot_id: i64,
    pub item_id: String,
    pub item_name: String,
    pub league_id: String,
    pub source_id: String,
    pub category_id: String,
    pub primary_value: f64,
    pub reference_currency: Option<String>,
    pub listing_count: Option<i64>,
    pub source_observed_at: i64,
    pub collection_job_id: i64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AnalyticsItemCandidate {
    pub item_id: String,
    pub item_name: String,
    pub category_id: String,
    pub primary_value: f64,
    pub reference_currency: Option<String>,
    pub listing_count: Option<i64>,
    pub observed_at: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AnalyticsCurrencyCandidate {
    pub currency_id: String,
    pub currency_name: String,
    pub category_id: String,
    pub exchange_rate: Option<f64>,
    pub primary_value: f64,
    pub reference_currency: String,
    pub observed_at: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CurrencyHistoryRecord {
    pub snapshot_id: i64,
    pub currency_id: String,
    pub currency_name: String,
    pub item_id: String,
    pub league_id: String,
    pub source_id: String,
    pub category_id: String,
    pub reference_currency: String,
    pub secondary_reference_currency: Option<String>,
    pub exchange_rate: Option<f64>,
    pub primary_value: f64,
    pub volume_primary_value: Option<f64>,
    pub max_volume_currency: Option<String>,
    pub max_volume_rate: Option<f64>,
    pub source_observed_at: i64,
    pub collection_job_id: i64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DataQuality {
    pub source_id: Option<String>,
    pub league_id: String,
    pub category_id: Option<String>,
    pub latest_observation_at: Option<i64>,
    pub observation_count: usize,
    pub measurement_window_start: Option<i64>,
    pub measurement_window_end: Option<i64>,
    pub status: AnalyticsStatus,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PricePoint {
    pub observed_at: i64,
    pub value: f64,
    pub average_7_day: Option<f64>,
    pub average_30_day: Option<f64>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PriceWindowMetric {
    pub window_days: u32,
    pub baseline_value: Option<f64>,
    pub absolute_change: Option<f64>,
    pub percentage_change: Option<f64>,
    pub baseline_observed_at: Option<i64>,
    pub status: AnalyticsStatus,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AverageMetric {
    pub value: Option<f64>,
    pub observation_count: usize,
    pub window_days: u32,
    pub label: String,
    pub status: AnalyticsStatus,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct VolatilityMetric {
    pub value: Option<f64>,
    pub observation_count: usize,
    pub return_count: usize,
    pub window_days: u32,
    pub label: &'static str,
    pub annualized: bool,
    pub status: AnalyticsStatus,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ItemAnalytics {
    pub item_id: String,
    pub item_name: String,
    pub latest_value: Option<f64>,
    pub previous_value: Option<f64>,
    pub absolute_change: Option<f64>,
    pub percentage_change: Option<f64>,
    pub seven_day: PriceWindowMetric,
    pub thirty_day: PriceWindowMetric,
    pub daily_average: AverageMetric,
    pub seven_day_average: AverageMetric,
    pub thirty_day_average: AverageMetric,
    pub configurable_average: AverageMetric,
    pub volatility: VolatilityMetric,
    pub data_quality: DataQuality,
    pub current_listing_count: Option<i64>,
    pub reference_currency: Option<String>,
    pub history: Vec<PricePoint>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CurrencyAnalytics {
    pub currency_id: String,
    pub currency_name: String,
    pub latest_exchange_rate: Option<f64>,
    pub latest_primary_value: Option<f64>,
    pub latest_volume_primary_value: Option<f64>,
    pub latest_max_volume_currency: Option<String>,
    pub latest_max_volume_rate: Option<f64>,
    pub absolute_change: Option<f64>,
    pub percentage_change: Option<f64>,
    pub seven_day: PriceWindowMetric,
    pub thirty_day: PriceWindowMetric,
    pub rolling_average: AverageMetric,
    pub volatility: VolatilityMetric,
    pub data_quality: DataQuality,
    pub history: Vec<PricePoint>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AnalyticsCounts {
    pub price_snapshot_count: i64,
    pub currency_snapshot_count: i64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RetentionPolicy {
    pub unit: String,
    pub amount: u32,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RetentionPreview {
    pub policy: RetentionPolicy,
    pub cutoff_at: Option<i64>,
    pub price_snapshots_to_delete: i64,
    pub currency_snapshots_to_delete: i64,
    pub total_snapshots_to_delete: i64,
    pub last_cleanup_at: Option<String>,
    pub last_cleanup_message: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RetentionResult {
    pub deleted_price_snapshots: i64,
    pub deleted_currency_snapshots: i64,
    pub total_deleted: i64,
    pub cutoff_at: i64,
    pub completed_at: String,
}
