use serde::Serialize;

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct League {
    pub id: String,
    pub name: String,
    pub active: bool,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct MarketCategory {
    pub id: String,
    pub display_name: String,
    pub api_category: String,
    pub collection_type: String,
    pub enabled: bool,
}

#[derive(Debug, Clone)]
pub struct MarketObservation {
    pub item_id: String,
    pub name: String,
    pub base_type: Option<String>,
    pub category_id: String,
    pub details_id: Option<String>,
    pub primary_value: f64,
    pub reference_currency: Option<String>,
    pub listing_count: Option<i64>,
    pub metadata_json: Option<String>,
}

#[derive(Debug, Clone)]
pub struct CurrencyRateObservation {
    pub item_id: String,
    pub category_id: String,
    pub currency_id: String,
    pub currency_name: String,
    pub reference_currency: String,
    pub secondary_reference_currency: Option<String>,
    pub exchange_rate: Option<f64>,
    pub primary_value: f64,
    pub volume_primary_value: Option<f64>,
    pub max_volume_currency: Option<String>,
    pub max_volume_rate: Option<f64>,
}

#[derive(Debug, Clone)]
pub struct MarketOverview {
    pub observations: Vec<MarketObservation>,
    pub currency_rates: Vec<CurrencyRateObservation>,
    pub reference_currency: Option<String>,
    pub retrieved_at: i64,
}

#[derive(Debug, Clone, Copy)]
pub struct SourceFetchMetadata {
    pub http_status: u16,
    pub from_cache: bool,
    pub not_modified: bool,
    pub source_observed_at: i64,
    pub last_checked_at: i64,
}

impl SourceFetchMetadata {
    pub fn collection_checked_at(self) -> i64 {
        self.last_checked_at
    }
}
