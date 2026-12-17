use super::service::{convert_amount, is_stale, valid_rate};

#[test]
fn exchange_rates_must_be_finite_and_strictly_positive() {
    assert_eq!(valid_rate(Some(28.68)), Some(28.68));
    assert_eq!(valid_rate(Some(1.0)), Some(1.0));
    assert_eq!(valid_rate(Some(0.0)), None);
    assert_eq!(valid_rate(Some(-1.0)), None);
    assert_eq!(valid_rate(Some(f64::INFINITY)), None);
    assert_eq!(valid_rate(Some(f64::NAN)), None);
    assert_eq!(valid_rate(None), None);
}

#[test]
fn freshness_uses_the_twenty_four_hour_boundary() {
    assert!(!is_stale(1_000, 1_000 + 86_400));
    assert!(is_stale(1_000, 1_000 + 86_401));
}

#[test]
fn exchange_map_rates_are_target_units_per_primary_and_apply_without_inversion() {
    assert_eq!(convert_amount(10.0, 28.68), Some(286.8));
    assert_eq!(convert_amount(10.0, 2.0), Some(20.0));
    assert_eq!(convert_amount(10.0, 1.0), Some(10.0));
    assert_eq!(convert_amount(10.0, f64::INFINITY), None);
    assert_eq!(convert_amount(f64::MAX, f64::MAX), None);
}
