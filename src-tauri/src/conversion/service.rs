use serde::Serialize;

use crate::{
    analytics::{AnalyticsItemCandidate, PriceHistoryRecord},
    db::{CurrentCurrencyRate, CurrentPriceRecord, Database},
    error::AppError,
};

const FRESHNESS_SECONDS: i64 = 24 * 60 * 60;

#[derive(Debug, Clone, Copy, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum ConversionQuality {
    Available,
    StaleItemData,
    StaleExchangeRate,
    UnavailableReferenceCurrency,
    UnavailableExchangeRate,
    InvalidExchangeRate,
    InvalidConvertedValue,
}

impl ConversionQuality {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Available => "available",
            Self::StaleItemData => "staleItemData",
            Self::StaleExchangeRate => "staleExchangeRate",
            Self::UnavailableReferenceCurrency => "unavailableReferenceCurrency",
            Self::UnavailableExchangeRate => "unavailableExchangeRate",
            Self::InvalidExchangeRate => "invalidExchangeRate",
            Self::InvalidConvertedValue => "invalidConvertedValue",
        }
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CurrencyOption {
    pub currency_id: String,
    pub currency_name: String,
    pub reference_currency: String,
    pub exchange_rate: Option<f64>,
    pub observed_at: i64,
    pub validity_status: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PriceConversion {
    pub original_value: f64,
    pub original_reference_currency: Option<String>,
    pub target_currency_id: String,
    pub target_currency_name: Option<String>,
    pub exchange_rate: Option<f64>,
    pub converted_value: Option<f64>,
    pub exchange_observed_at: Option<i64>,
    pub item_observed_at: i64,
    pub matching_method: Option<String>,
    pub quality_status: ConversionQuality,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ItemValuation {
    pub item_id: String,
    pub item_name: String,
    pub league_id: String,
    pub category_id: String,
    pub source_id: String,
    pub original_value: f64,
    pub original_reference_currency: Option<String>,
    pub listing_count: Option<i64>,
    pub item_observed_at: i64,
    pub collection_job_id: Option<i64>,
    pub conversion: Option<PriceConversion>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HistoricalValuation {
    pub snapshot_id: i64,
    pub item_id: String,
    pub item_name: String,
    pub league_id: String,
    pub category_id: String,
    pub original_value: f64,
    pub original_reference_currency: Option<String>,
    pub item_observed_at: i64,
    pub collection_job_id: i64,
    pub conversion: Option<PriceConversion>,
}

#[derive(Clone)]
pub struct ConversionService {
    database: Database,
}

impl ConversionService {
    pub fn new(database: Database) -> Self {
        Self { database }
    }

    pub async fn discover_currencies(
        &self,
        league_id: &str,
    ) -> Result<Vec<CurrencyOption>, AppError> {
        let rows = self
            .database
            .current_currency_rate_records(league_id)
            .await?;
        let mut selected = std::collections::HashMap::<String, CurrencyOption>::new();
        for row in rows {
            let valid = valid_rate(row.exchange_rate);
            let entry = selected.entry(row.currency_id.clone());
            if entry
                .or_insert_with(|| currency_option(&row, valid))
                .observed_at
                < row.observed_at
            {
                selected.insert(row.currency_id.clone(), currency_option(&row, valid));
            }
        }
        let mut currencies = selected.into_values().collect::<Vec<_>>();
        currencies.sort_by(|left, right| left.currency_name.cmp(&right.currency_name));
        Ok(currencies)
    }

    pub async fn current_valuation(
        &self,
        item_id: &str,
        league_id: &str,
        category_id: &str,
        target_currency_id: Option<&str>,
    ) -> Result<Option<ItemValuation>, AppError> {
        let Some(row) = self
            .database
            .current_price_record(item_id, league_id, category_id)
            .await?
        else {
            return Ok(None);
        };
        let conversion = if let Some(target) = target_currency_id {
            Some(self.convert_current(&row, target).await?)
        } else {
            None
        };
        Ok(Some(current_valuation(row, conversion)))
    }

    pub async fn search_items(
        &self,
        league_id: &str,
        category_id: &str,
        query: &str,
        limit: u32,
    ) -> Result<Vec<AnalyticsItemCandidate>, AppError> {
        crate::analytics::AnalyticsService::new(self.database.clone())
            .items(league_id, category_id, query, limit)
            .await
    }

    pub async fn historical_valuations(
        &self,
        item_id: &str,
        league_id: &str,
        category_id: &str,
        target_currency_id: &str,
        from: Option<i64>,
        to: Option<i64>,
        limit: u32,
        offset: u32,
    ) -> Result<Vec<HistoricalValuation>, AppError> {
        let records = self
            .database
            .price_history_records(
                item_id,
                league_id,
                Some(category_id),
                from,
                to,
                limit,
                offset,
            )
            .await?;
        let mut converted = Vec::with_capacity(records.len());
        for record in records {
            let reference = match record.reference_currency.clone() {
                Some(reference) => Some(reference),
                None => self
                    .database
                    .currency_reference_for_price(
                        league_id,
                        &record.source_id,
                        Some(record.collection_job_id),
                        record.source_observed_at,
                    )
                    .await?
                    .map(|value| value.0),
            };
            let conversion = if let Some(reference) = reference.as_deref() {
                Some(
                    self.convert_historical(&record, reference, target_currency_id)
                        .await?,
                )
            } else {
                Some(unavailable_conversion(
                    record.primary_value,
                    None,
                    target_currency_id,
                    record.source_observed_at,
                    ConversionQuality::UnavailableReferenceCurrency,
                ))
            };
            converted.push(HistoricalValuation {
                snapshot_id: record.snapshot_id,
                item_id: record.item_id,
                item_name: record.item_name,
                league_id: record.league_id,
                category_id: record.category_id,
                original_value: record.primary_value,
                original_reference_currency: reference,
                item_observed_at: record.source_observed_at,
                collection_job_id: record.collection_job_id,
                conversion,
            });
        }
        Ok(converted)
    }

    async fn convert_current(
        &self,
        item: &CurrentPriceRecord,
        target_currency_id: &str,
    ) -> Result<PriceConversion, AppError> {
        let reference = match item.reference_currency.clone() {
            Some(reference) => Some((reference, item.observed_at)),
            None => {
                self.database
                    .currency_reference_for_price(
                        &item.league_id,
                        &item.source_id,
                        item.collection_job_id,
                        item.observed_at,
                    )
                    .await?
            }
        };
        let Some((reference, _reference_at)) = reference else {
            return Ok(unavailable_conversion(
                item.primary_value,
                None,
                target_currency_id,
                item.observed_at,
                ConversionQuality::UnavailableReferenceCurrency,
            ));
        };

        if target_currency_id == reference {
            let status = if is_stale(item.observed_at, now_seconds()) {
                ConversionQuality::StaleItemData
            } else {
                ConversionQuality::Available
            };
            return Ok(PriceConversion {
                original_value: item.primary_value,
                original_reference_currency: Some(reference),
                target_currency_id: target_currency_id.into(),
                target_currency_name: Some(target_currency_id.into()),
                exchange_rate: Some(1.0),
                converted_value: (status == ConversionQuality::Available)
                    .then_some(item.primary_value),
                exchange_observed_at: Some(item.observed_at),
                item_observed_at: item.observed_at,
                matching_method: Some("identity".into()),
                quality_status: status,
            });
        }

        let rates = self
            .database
            .current_currency_rate_records(&item.league_id)
            .await?;
        let rate = rates
            .into_iter()
            .filter(|rate| {
                rate.currency_id == target_currency_id
                    && rate.reference_currency == reference
                    && rate.source_id == item.source_id
            })
            .max_by_key(|rate| rate.observed_at);
        let Some(rate) = rate else {
            return Ok(unavailable_conversion(
                item.primary_value,
                Some(reference),
                target_currency_id,
                item.observed_at,
                ConversionQuality::UnavailableExchangeRate,
            ));
        };
        let Some(exchange_rate) = valid_rate(rate.exchange_rate) else {
            return Ok(unavailable_conversion(
                item.primary_value,
                Some(reference),
                target_currency_id,
                item.observed_at,
                ConversionQuality::InvalidExchangeRate,
            ));
        };
        let stale_item = is_stale(item.observed_at, now_seconds());
        let stale_rate = is_stale(rate.observed_at, now_seconds());
        let quality_status = if stale_rate {
            ConversionQuality::StaleExchangeRate
        } else if stale_item {
            ConversionQuality::StaleItemData
        } else {
            ConversionQuality::Available
        };
        let converted_value = (quality_status == ConversionQuality::Available)
            .then(|| convert_amount(item.primary_value, exchange_rate))
            .flatten();
        let quality_status =
            if quality_status == ConversionQuality::Available && converted_value.is_none() {
                ConversionQuality::InvalidConvertedValue
            } else {
                quality_status
            };
        Ok(PriceConversion {
            original_value: item.primary_value,
            original_reference_currency: Some(reference),
            target_currency_id: target_currency_id.into(),
            target_currency_name: Some(rate.currency_name),
            exchange_rate: Some(exchange_rate),
            converted_value,
            exchange_observed_at: Some(rate.observed_at),
            item_observed_at: item.observed_at,
            matching_method: Some("latestCompatible".into()),
            quality_status,
        })
    }

    async fn convert_historical(
        &self,
        item: &PriceHistoryRecord,
        reference: &str,
        target_currency_id: &str,
    ) -> Result<PriceConversion, AppError> {
        if target_currency_id == reference {
            return Ok(PriceConversion {
                original_value: item.primary_value,
                original_reference_currency: Some(reference.into()),
                target_currency_id: target_currency_id.into(),
                target_currency_name: Some(target_currency_id.into()),
                exchange_rate: Some(1.0),
                converted_value: Some(item.primary_value),
                exchange_observed_at: Some(item.source_observed_at),
                item_observed_at: item.source_observed_at,
                matching_method: Some("identity".into()),
                quality_status: ConversionQuality::Available,
            });
        }
        let rate = self
            .database
            .compatible_currency_rate(
                target_currency_id,
                &item.league_id,
                &item.source_id,
                reference,
                Some(item.collection_job_id),
                item.source_observed_at,
            )
            .await?;
        let Some(rate) = rate else {
            return Ok(unavailable_conversion(
                item.primary_value,
                Some(reference.into()),
                target_currency_id,
                item.source_observed_at,
                ConversionQuality::UnavailableExchangeRate,
            ));
        };
        let Some(exchange_rate) = valid_rate(rate.exchange_rate) else {
            return Ok(unavailable_conversion(
                item.primary_value,
                Some(reference.into()),
                target_currency_id,
                item.source_observed_at,
                ConversionQuality::InvalidExchangeRate,
            ));
        };
        let converted_value = convert_amount(item.primary_value, exchange_rate);
        let quality_status = if converted_value.is_some() {
            ConversionQuality::Available
        } else {
            ConversionQuality::InvalidConvertedValue
        };
        Ok(PriceConversion {
            original_value: item.primary_value,
            original_reference_currency: Some(reference.into()),
            target_currency_id: target_currency_id.into(),
            target_currency_name: Some(rate.currency_name),
            exchange_rate: Some(exchange_rate),
            converted_value,
            exchange_observed_at: Some(rate.source_observed_at),
            item_observed_at: item.source_observed_at,
            matching_method: Some(
                if Some(rate.collection_job_id) == Some(item.collection_job_id) {
                    "sameCollectionJob"
                } else {
                    "precedingExchangeObservation"
                }
                .into(),
            ),
            quality_status,
        })
    }
}

fn current_valuation(
    row: CurrentPriceRecord,
    conversion: Option<PriceConversion>,
) -> ItemValuation {
    let original_reference_currency = row.reference_currency.or_else(|| {
        conversion
            .as_ref()
            .and_then(|conversion| conversion.original_reference_currency.clone())
    });
    ItemValuation {
        item_id: row.item_id,
        item_name: row.item_name,
        league_id: row.league_id,
        category_id: row.category_id,
        source_id: row.source_id,
        original_value: row.primary_value,
        original_reference_currency,
        listing_count: row.listing_count,
        item_observed_at: row.observed_at,
        collection_job_id: row.collection_job_id,
        conversion,
    }
}

fn currency_option(row: &CurrentCurrencyRate, rate: Option<f64>) -> CurrencyOption {
    CurrencyOption {
        currency_id: row.currency_id.clone(),
        currency_name: row.currency_name.clone(),
        reference_currency: row.reference_currency.clone(),
        exchange_rate: rate,
        observed_at: row.observed_at,
        validity_status: if rate.is_some() {
            "valid"
        } else {
            "invalidOrMissing"
        }
        .into(),
    }
}

pub(super) fn valid_rate(rate: Option<f64>) -> Option<f64> {
    rate.filter(|value| value.is_finite() && *value > 0.0)
}

pub(super) fn convert_amount(original_value: f64, target_units_per_primary: f64) -> Option<f64> {
    (original_value.is_finite()
        && original_value >= 0.0
        && target_units_per_primary.is_finite()
        && target_units_per_primary > 0.0)
        .then_some(original_value * target_units_per_primary)
        .filter(|value| value.is_finite())
}

fn unavailable_conversion(
    original_value: f64,
    reference_currency: Option<String>,
    target_currency_id: &str,
    item_observed_at: i64,
    quality_status: ConversionQuality,
) -> PriceConversion {
    PriceConversion {
        original_value,
        original_reference_currency: reference_currency,
        target_currency_id: target_currency_id.into(),
        target_currency_name: None,
        exchange_rate: None,
        converted_value: None,
        exchange_observed_at: None,
        item_observed_at,
        matching_method: None,
        quality_status,
    }
}

pub(super) fn is_stale(observed_at: i64, now: i64) -> bool {
    now.saturating_sub(observed_at) > FRESHNESS_SECONDS
}

fn now_seconds() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs() as i64
}
