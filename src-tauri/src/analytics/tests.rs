use super::{
    model::{AnalyticsStatus, CurrencyHistoryRecord, PriceHistoryRecord},
    service::{calculate_currency, calculate_item},
};

const DAY: i64 = 86_400;

fn now() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs() as i64
}

fn price(at: i64, value: f64) -> PriceHistoryRecord {
    PriceHistoryRecord {
        snapshot_id: at,
        item_id: "item-1".into(),
        item_name: "Test Item".into(),
        league_id: "League One".into(),
        source_id: "poe_ninja".into(),
        category_id: "unique_weapons".into(),
        primary_value: value,
        reference_currency: Some("exalted".into()),
        listing_count: Some(10),
        source_observed_at: at,
        collection_job_id: 1,
    }
}

fn currency(at: i64, rate: Option<f64>, primary: f64) -> CurrencyHistoryRecord {
    CurrencyHistoryRecord {
        snapshot_id: at,
        currency_id: "chaos".into(),
        currency_name: "Chaos Orb".into(),
        item_id: "exchange:Currency:chaos".into(),
        league_id: "League One".into(),
        source_id: "poe_ninja".into(),
        category_id: "currency".into(),
        reference_currency: "divine".into(),
        secondary_reference_currency: Some("chaos".into()),
        exchange_rate: rate,
        primary_value: primary,
        volume_primary_value: Some(120.0),
        max_volume_currency: Some("divine".into()),
        max_volume_rate: Some(0.034),
        source_observed_at: at,
        collection_job_id: 1,
    }
}

#[test]
fn price_movement_averages_and_window_comparisons_use_observations() {
    let now = now();
    let records = vec![
        price(now - 40 * DAY, 8.0),
        price(now - 10 * DAY, 10.0),
        price(now - 7 * DAY - 1, 12.0),
        price(now - DAY, 15.0),
    ];
    let result = calculate_item("item-1", &records, 30, 7, now);
    assert_eq!(result.latest_value, Some(15.0));
    assert_eq!(result.previous_value, Some(12.0));
    assert_eq!(result.absolute_change, Some(3.0));
    assert_eq!(result.percentage_change, Some(25.0));
    assert_eq!(result.seven_day.baseline_value, Some(10.0));
    assert_eq!(result.seven_day.absolute_change, Some(5.0));
    assert_eq!(result.seven_day.percentage_change, Some(50.0));
    assert_eq!(result.thirty_day.status, AnalyticsStatus::Available);
    assert_eq!(result.daily_average.value, Some(15.0));
    assert_eq!(result.seven_day_average.value, Some(13.5));
    assert!((result.thirty_day_average.value.unwrap() - 12.3333333333).abs() < 1e-8);
    assert_eq!(result.data_quality.observation_count, 4);
    assert_eq!(result.history.len(), 3);
}

#[test]
fn volatility_uses_sample_standard_deviation_of_successive_log_returns() {
    let now = now();
    let records = vec![
        price(now - 2 * DAY, 10.0),
        price(now - DAY, 12.0),
        price(now, 15.0),
    ];
    let result = calculate_item("item-1", &records, 30, 7, now);
    let first = (12.0_f64 / 10.0).ln();
    let second = (15.0_f64 / 12.0).ln();
    let mean = (first + second) / 2.0;
    let expected = (((first - mean).powi(2) + (second - mean).powi(2)) / 1.0).sqrt();
    assert!((result.volatility.value.unwrap() - expected).abs() < 1e-12);
    assert_eq!(result.volatility.observation_count, 3);
    assert_eq!(result.volatility.return_count, 2);
    assert_eq!(result.volatility.label, "observed-step volatility");
    assert!(!result.volatility.annualized);
}

#[test]
fn missing_stale_zero_and_negative_price_inputs_are_not_fabricated() {
    let now = now();
    let empty = calculate_item("item-1", &[], 30, 7, now);
    assert_eq!(
        empty.data_quality.status,
        AnalyticsStatus::UnavailableSourceData
    );
    assert_eq!(empty.latest_value, None);
    assert_eq!(
        empty.volatility.status,
        AnalyticsStatus::UnavailableSourceData
    );

    let stale_records = vec![price(now - 3 * DAY, 5.0)];
    let stale = calculate_item("item-1", &stale_records, 30, 7, now);
    assert_eq!(stale.data_quality.status, AnalyticsStatus::Stale);

    let non_positive = vec![
        price(now - 2 * DAY, 0.0),
        price(now - DAY, -1.0),
        price(now, 4.0),
    ];
    let filtered = calculate_item("item-1", &non_positive, 30, 7, now);
    assert_eq!(
        filtered.volatility.status,
        AnalyticsStatus::InsufficientObservations
    );
    assert_eq!(filtered.volatility.observation_count, 1);
    assert_eq!(
        filtered.seven_day.status,
        AnalyticsStatus::InsufficientObservations
    );
}

#[test]
fn currency_exchange_analytics_do_not_substitute_primary_valuation_for_ratio() {
    let now = now();
    let records = vec![
        currency(now - 8 * DAY, Some(20.0), 0.05),
        currency(now - DAY, Some(25.0), 0.04),
    ];
    let result = calculate_currency("chaos", &records, 30, 1, now);
    assert_eq!(result.latest_exchange_rate, Some(25.0));
    assert_eq!(result.latest_primary_value, Some(0.04));
    assert_eq!(result.latest_volume_primary_value, Some(120.0));
    assert_eq!(result.seven_day.baseline_value, Some(20.0));
    assert_eq!(result.seven_day.percentage_change, Some(25.0));
    assert_eq!(result.rolling_average.value, Some(25.0));
    assert_eq!(result.history.len(), 2);
}

#[test]
fn currency_history_without_a_valid_ratio_reports_unavailable_source_data() {
    let now = now();
    let records = vec![currency(now, None, 0.04)];
    let result = calculate_currency("chaos", &records, 30, 7, now);
    assert_eq!(result.latest_primary_value, Some(0.04));
    assert_eq!(result.latest_exchange_rate, None);
    assert_eq!(
        result.data_quality.status,
        AnalyticsStatus::UnavailableSourceData
    );
    assert!(result.history.is_empty());
}

#[test]
fn currency_quality_counts_only_valid_exchange_rate_observations() {
    let now = now();
    let records = vec![
        currency(now - DAY, Some(20.0), 0.05),
        currency(now, None, 0.04),
    ];
    let result = calculate_currency("chaos", &records, 30, 7, now);
    assert_eq!(result.data_quality.observation_count, 1);
    assert_eq!(result.data_quality.latest_observation_at, Some(now - DAY));
    assert_eq!(
        result.data_quality.status,
        AnalyticsStatus::InsufficientObservations
    );
    assert_eq!(result.latest_exchange_rate, None);
    assert_eq!(result.latest_primary_value, Some(0.04));
    assert_eq!(result.latest_volume_primary_value, Some(120.0));
}

#[test]
fn currency_without_any_valid_exchange_rates_is_unavailable_but_keeps_valuations() {
    let now = now();
    let records = vec![
        currency(now - DAY, None, 0.05),
        currency(now, Some(f64::INFINITY), 0.04),
    ];
    let result = calculate_currency("chaos", &records, 30, 7, now);
    assert_eq!(result.data_quality.observation_count, 0);
    assert_eq!(result.data_quality.latest_observation_at, None);
    assert_eq!(
        result.data_quality.status,
        AnalyticsStatus::UnavailableSourceData
    );
    assert_eq!(
        result.volatility.status,
        AnalyticsStatus::UnavailableSourceData
    );
    assert_eq!(result.latest_exchange_rate, Some(f64::INFINITY));
    assert_eq!(result.latest_primary_value, Some(0.04));
    assert_eq!(result.latest_volume_primary_value, Some(120.0));
}

#[test]
fn stale_latest_valid_currency_rate_is_not_made_fresh_by_a_newer_missing_rate() {
    let now = now();
    let stale_at = now - 2 * DAY;
    let records = vec![
        currency(stale_at, Some(20.0), 0.05),
        currency(now, None, 0.04),
    ];
    let result = calculate_currency("chaos", &records, 30, 7, now);
    assert_eq!(result.data_quality.observation_count, 1);
    assert_eq!(result.data_quality.latest_observation_at, Some(stale_at));
    assert_eq!(result.data_quality.status, AnalyticsStatus::Stale);
    assert_eq!(result.volatility.status, AnalyticsStatus::Stale);
    assert_eq!(result.latest_primary_value, Some(0.04));
    assert_eq!(result.latest_volume_primary_value, Some(120.0));
}
