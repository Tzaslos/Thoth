use std::{collections::HashMap, sync::Arc, time::Duration};

use async_trait::async_trait;
use serde::Deserialize;
use serde_json::{json, Value};
use tokio_util::sync::CancellationToken;

use crate::{
    db::Database,
    error::AppError,
    sources::{
        http::{CachedHttpClient, HttpTransport, ReqwestTransport},
        CurrencyRateObservation, League, MarketCategory, MarketObservation, MarketOverview,
        SourceError, SourceFetchMetadata,
    },
};

const API_ROOT: &str = "https://poe.ninja/poe2/api/economy";
const MAX_RESPONSE_BYTES: usize = 4 * 1024 * 1024;

#[derive(Debug, Clone)]
pub struct PoeNinjaSourceConfig {
    pub timeout: Duration,
    pub retry_max_attempts: u8,
    pub retry_base_delay: Duration,
    pub contact: Option<String>,
}

impl Default for PoeNinjaSourceConfig {
    fn default() -> Self {
        Self {
            timeout: Duration::from_secs(20),
            retry_max_attempts: 3,
            retry_base_delay: Duration::from_millis(500),
            contact: std::env::var("THOTH_CONTACT")
                .ok()
                .filter(|value| !value.trim().is_empty()),
        }
    }
}

#[async_trait]
pub trait MarketSource: Send + Sync {
    async fn fetch_leagues(
        &self,
        cancellation: &CancellationToken,
    ) -> Result<(Vec<League>, SourceFetchMetadata), SourceError>;

    async fn fetch_overview(
        &self,
        league: &League,
        category: &MarketCategory,
        cancellation: &CancellationToken,
    ) -> Result<(MarketOverview, SourceFetchMetadata), SourceError>;
}

pub struct PoeNinjaSource {
    http: CachedHttpClient,
}

impl PoeNinjaSource {
    pub fn new(database: Database, config: PoeNinjaSourceConfig) -> Result<Self, SourceError> {
        let contact = config.contact.as_deref();
        let transport = Arc::new(ReqwestTransport::new(config.timeout, contact)?);
        let mut user_agent = "THOTH/0.1 (+https://github.com/Tzaslos/Thoth)".to_owned();
        if let Some(contact) = contact.filter(|contact| !contact.trim().is_empty()) {
            user_agent.push_str(&format!(" contact={}", contact.trim()));
        }
        Ok(Self::with_transport(
            database, config, transport, user_agent,
        ))
    }

    pub fn with_transport(
        database: Database,
        config: PoeNinjaSourceConfig,
        transport: Arc<dyn HttpTransport>,
        user_agent: String,
    ) -> Self {
        Self {
            http: CachedHttpClient::new(
                database,
                transport,
                user_agent,
                MAX_RESPONSE_BYTES,
                config.retry_max_attempts,
                config.retry_base_delay,
            ),
        }
    }

    pub async fn live_check(
        &self,
        cancellation: &CancellationToken,
    ) -> Result<LiveCheckReport, SourceError> {
        let (leagues, _) = self.fetch_leagues(cancellation).await?;
        let Some(league) = leagues.first() else {
            return Err(SourceError::InvalidPayload(
                "the league endpoint returned an empty list".into(),
            ));
        };
        let currency_category = MarketCategory {
            id: "currency".into(),
            display_name: "Currency".into(),
            api_category: "Currency".into(),
            collection_type: "exchange".into(),
            enabled: true,
        };
        let stash_category = MarketCategory {
            id: "unique_weapons".into(),
            display_name: "Unique Weapons".into(),
            api_category: "UniqueWeapons".into(),
            collection_type: "stash".into(),
            enabled: true,
        };
        let (currency, currency_metadata) = self
            .fetch_overview(league, &currency_category, cancellation)
            .await?;
        let (stash, stash_metadata) = self
            .fetch_overview(league, &stash_category, cancellation)
            .await?;
        Ok(LiveCheckReport {
            league_id: league.id.clone(),
            league_name: league.name.clone(),
            currency_items: currency.observations.len(),
            currency_rates: currency.currency_rates.len(),
            currency_status: currency_metadata.http_status,
            stash_items: stash.observations.len(),
            stash_status: stash_metadata.http_status,
            sample_currency_id: currency
                .currency_rates
                .first()
                .map(|rate| rate.currency_id.clone()),
            sample_stash_item: stash.observations.first().map(|item| item.name.clone()),
        })
    }

    fn endpoint_url(
        &self,
        kind: &str,
        league_id: Option<&str>,
        category: Option<&str>,
    ) -> Result<reqwest::Url, SourceError> {
        let url = if kind == "leagues" {
            reqwest::Url::parse(&format!("{API_ROOT}/leagues"))
                .map_err(|_| SourceError::UnapprovedHost)
        } else {
            let route = match kind {
                "exchange" => "exchange/current/overview",
                "stash" => "stash/current/item/overview",
                _ => return Err(SourceError::UnapprovedHost),
            };
            let mut url = reqwest::Url::parse(&format!("{API_ROOT}/{route}"))
                .map_err(|_| SourceError::UnapprovedHost)?;
            let mut query = url.query_pairs_mut();
            query.append_pair(
                "league",
                league_id.ok_or_else(|| {
                    SourceError::InvalidPayload("missing league identifier".into())
                })?,
            );
            query.append_pair(
                "type",
                category.ok_or_else(|| {
                    SourceError::InvalidPayload("missing category identifier".into())
                })?,
            );
            drop(query);
            Ok(url)
        }
        .map_err(|_| SourceError::UnapprovedHost)?;
        crate::sources::http::validate_url(&url)?;
        Ok(url)
    }
}

#[derive(Debug, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LiveCheckReport {
    pub league_id: String,
    pub league_name: String,
    pub currency_items: usize,
    pub currency_rates: usize,
    pub currency_status: u16,
    pub stash_items: usize,
    pub stash_status: u16,
    pub sample_currency_id: Option<String>,
    pub sample_stash_item: Option<String>,
}

#[async_trait]
impl MarketSource for PoeNinjaSource {
    async fn fetch_leagues(
        &self,
        cancellation: &CancellationToken,
    ) -> Result<(Vec<League>, SourceFetchMetadata), SourceError> {
        let url = self.endpoint_url("leagues", None, None)?;
        let (response, metadata) = self
            .http
            .get_json::<Vec<LeagueDto>>("poe_ninja:leagues", url, cancellation)
            .await
            .map_err(source_error)?;

        let mut seen = std::collections::HashSet::new();
        let mut leagues = Vec::with_capacity(response.len());
        for league in response {
            let id = normalize_text(league.id, "league id")?;
            let name = normalize_text(league.name, "league name")?;
            if id.len() > 200 || name.len() > 200 {
                return Err(SourceError::InvalidPayload(
                    "league identifiers and names must be at most 200 characters".into(),
                ));
            }
            if seen.insert(id.clone()) {
                leagues.push(League {
                    id,
                    name,
                    active: true,
                });
            }
        }
        Ok((leagues, metadata))
    }

    async fn fetch_overview(
        &self,
        league: &League,
        category: &MarketCategory,
        cancellation: &CancellationToken,
    ) -> Result<(MarketOverview, SourceFetchMetadata), SourceError> {
        let endpoint = if category.collection_type == "exchange" {
            "exchange"
        } else {
            "stash"
        };
        let url = self.endpoint_url(endpoint, Some(&league.id), Some(&category.api_category))?;
        let cache_key = format!(
            "poe_ninja:{endpoint}:{}:{}",
            league.id, category.api_category
        );
        let (response, metadata) = self
            .http
            .get_json::<OverviewDto>(&cache_key, url, cancellation)
            .await
            .map_err(source_error)?;
        let mut overview = normalize_overview(response, category)?;
        overview.retrieved_at = metadata.source_observed_at;
        Ok((overview, metadata))
    }
}

fn source_error(error: AppError) -> SourceError {
    match error {
        AppError::Source(error) => error,
        _ => SourceError::Cache,
    }
}

fn normalize_text(value: String, field: &str) -> Result<String, SourceError> {
    let value = value.trim().to_owned();
    if value.is_empty() || value.contains('\0') {
        return Err(SourceError::InvalidPayload(format!(
            "{field} is empty or invalid"
        )));
    }
    Ok(value)
}

fn scalar_id(value: &Value, field: &str) -> Result<String, SourceError> {
    let id = match value {
        Value::String(value) => value.clone(),
        Value::Number(value) => value.to_string(),
        _ => {
            return Err(SourceError::InvalidPayload(format!(
                "{field} must be a string or number"
            )))
        }
    };
    normalize_text(id, field)
}

fn valid_value(value: Option<f64>, field: &str) -> Result<f64, SourceError> {
    let value = value.ok_or_else(|| SourceError::InvalidPayload(format!("{field} is missing")))?;
    if !value.is_finite() || value < 0.0 {
        return Err(SourceError::InvalidPayload(format!(
            "{field} must be a finite non-negative number"
        )));
    }
    Ok(value)
}

fn normalize_overview(
    response: OverviewDto,
    category: &MarketCategory,
) -> Result<MarketOverview, SourceError> {
    let lines = response
        .lines
        .ok_or_else(|| SourceError::InvalidPayload("overview is missing its lines array".into()))?;
    let retrieved_at = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs() as i64;

    match category.collection_type.as_str() {
        "exchange" => normalize_exchange(
            response.core.ok_or_else(|| {
                SourceError::InvalidPayload("exchange overview is missing its core".into())
            })?,
            lines,
            category,
            retrieved_at,
        ),
        "stash" => normalize_stash(lines, category, retrieved_at),
        _ => Err(SourceError::InvalidPayload(
            "unknown category collection type".into(),
        )),
    }
}

fn normalize_exchange(
    core: ExchangeCoreDto,
    lines: Vec<OverviewLineDto>,
    category: &MarketCategory,
    retrieved_at: i64,
) -> Result<MarketOverview, SourceError> {
    let primary = core
        .primary
        .as_deref()
        .map(|value| normalize_text(value.to_owned(), "primary reference currency"))
        .transpose()?
        .ok_or_else(|| {
            SourceError::InvalidPayload(
                "exchange overview is missing its primary reference currency".into(),
            )
        })?;
    let secondary = core
        .secondary
        .as_deref()
        .map(|value| normalize_text(value.to_owned(), "secondary reference currency"))
        .transpose()?;
    let names = core
        .items
        .unwrap_or_default()
        .into_iter()
        .filter_map(|item| {
            let id = scalar_id(&item.id, "exchange currency id").ok()?;
            let name = item.name.filter(|name| !name.trim().is_empty())?;
            Some((id, name))
        })
        .collect::<HashMap<_, _>>();
    let rates = core.rates.unwrap_or_default();
    let mut observations = Vec::with_capacity(lines.len());
    let mut currency_rates = Vec::with_capacity(lines.len());
    for line in lines {
        let currency_id = scalar_id(&line.id, "exchange line id")?;
        let primary_value = valid_value(line.primary_value, "primaryValue")?;
        let item_name = names
            .get(&currency_id)
            .cloned()
            .unwrap_or_else(|| currency_id.clone());
        let item_id = format!("exchange:{}:{currency_id}", category.api_category);
        let exchange_rate = rates
            .get(&currency_id)
            .and_then(Value::as_f64)
            .filter(|rate| rate.is_finite() && *rate >= 0.0);
        let volume_primary_value =
            optional_nonnegative(line.volume_primary_value, "volumePrimaryValue")?;
        let max_volume_rate = optional_nonnegative(line.max_volume_rate, "maxVolumeRate")?;

        observations.push(MarketObservation {
            item_id: item_id.clone(),
            name: item_name.clone(),
            base_type: None,
            category_id: category.id.clone(),
            details_id: names
                .contains_key(&currency_id)
                .then(|| currency_id.clone()),
            primary_value,
            reference_currency: Some(primary.clone()),
            listing_count: None,
            metadata_json: None,
        });
        currency_rates.push(CurrencyRateObservation {
            item_id,
            category_id: category.id.clone(),
            currency_id,
            currency_name: item_name,
            reference_currency: primary.clone(),
            secondary_reference_currency: secondary.clone(),
            exchange_rate,
            primary_value,
            volume_primary_value,
            max_volume_currency: line
                .max_volume_currency
                .filter(|value| !value.trim().is_empty()),
            max_volume_rate,
        });
    }
    Ok(MarketOverview {
        observations,
        currency_rates,
        reference_currency: Some(primary),
        retrieved_at,
    })
}

fn normalize_stash(
    lines: Vec<OverviewLineDto>,
    category: &MarketCategory,
    retrieved_at: i64,
) -> Result<MarketOverview, SourceError> {
    let mut observations = Vec::with_capacity(lines.len());
    for line in lines {
        let line_id = scalar_id(&line.id, "stash line id")?;
        let name = normalize_text(
            line.name.clone().ok_or_else(|| {
                SourceError::InvalidPayload("stash item is missing its name".into())
            })?,
            "item name",
        )?;
        let item_key = line
            .item_id
            .as_ref()
            .and_then(|value| scalar_id(value, "itemId").ok())
            .or_else(|| {
                line.details_id
                    .as_deref()
                    .map(str::trim)
                    .filter(|value| !value.is_empty())
                    .map(str::to_owned)
            })
            .unwrap_or_else(|| format!("line-{line_id}"));
        let item_id = format!("stash:{}:{item_key}", category.api_category);
        let primary_value = valid_value(line.primary_value, "primaryValue")?;
        let listing_count = line.listing_count;
        if listing_count.is_some_and(|count| count < 0) {
            return Err(SourceError::InvalidPayload(
                "listingCount must be non-negative".into(),
            ));
        }
        let metadata_json = stash_metadata(&line)?;
        observations.push(MarketObservation {
            item_id,
            name,
            base_type: line.base_type.filter(|value| !value.trim().is_empty()),
            category_id: category.id.clone(),
            details_id: line.details_id.filter(|value| !value.trim().is_empty()),
            primary_value,
            reference_currency: None,
            listing_count,
            metadata_json,
        });
    }
    Ok(MarketOverview {
        observations,
        currency_rates: Vec::new(),
        reference_currency: None,
        retrieved_at,
    })
}

fn optional_nonnegative(value: Option<f64>, field: &str) -> Result<Option<f64>, SourceError> {
    match value {
        Some(value) if !value.is_finite() || value < 0.0 => Err(SourceError::InvalidPayload(
            format!("{field} must be a finite non-negative number"),
        )),
        value => Ok(value),
    }
}

fn stash_metadata(line: &OverviewLineDto) -> Result<Option<String>, SourceError> {
    let metadata = json!({
        "variant": line.variant,
        "category": line.category,
        "corrupted": line.corrupted,
        "levelRequired": line.level_required,
        "implicitModifiers": line.implicit_modifiers,
        "explicitModifiers": line.explicit_modifiers,
        "grantedSkillModifiers": line.granted_skill_modifiers,
        "propertyModifiers": line.property_modifiers,
        "requirementModifiers": line.requirement_modifiers,
        "utilityModifiers": line.utility_modifiers,
        "icon": line.icon,
        "flavourText": line.flavour_text,
        "sparkLine": line.spark_line,
        "limitedTo": line.limited_to,
        "radius": line.radius,
    });
    let object = metadata
        .as_object()
        .ok_or_else(|| SourceError::InvalidPayload("failed to normalize item metadata".into()))?;
    let metadata = object
        .iter()
        .filter(|(_, value)| !value.is_null())
        .map(|(key, value)| (key.clone(), value.clone()))
        .collect::<serde_json::Map<_, _>>();
    if metadata.is_empty() {
        return Ok(None);
    }
    serde_json::to_string(&Value::Object(metadata))
        .map(Some)
        .map_err(|_| SourceError::InvalidJson)
}

#[derive(Debug, Deserialize)]
struct LeagueDto {
    id: String,
    name: String,
}

#[derive(Debug, Deserialize)]
struct OverviewDto {
    #[serde(default)]
    core: Option<ExchangeCoreDto>,
    #[serde(default)]
    lines: Option<Vec<OverviewLineDto>>,
}

#[derive(Debug, Deserialize)]
struct ExchangeCoreDto {
    #[serde(default)]
    primary: Option<String>,
    #[serde(default)]
    secondary: Option<String>,
    #[serde(default)]
    rates: Option<HashMap<String, Value>>,
    #[serde(default)]
    items: Option<Vec<ExchangeItemDto>>,
}

#[derive(Debug, Deserialize)]
struct ExchangeItemDto {
    id: Value,
    #[serde(default)]
    name: Option<String>,
}

#[derive(Debug, Deserialize, serde::Serialize)]
#[serde(rename_all = "camelCase")]
struct OverviewLineDto {
    id: Value,
    #[serde(default)]
    item_id: Option<Value>,
    #[serde(default)]
    details_id: Option<String>,
    #[serde(default)]
    name: Option<String>,
    #[serde(default)]
    base_type: Option<String>,
    #[serde(default)]
    variant: Option<Value>,
    #[serde(default)]
    category: Option<Value>,
    #[serde(default)]
    primary_value: Option<f64>,
    #[serde(default)]
    volume_primary_value: Option<f64>,
    #[serde(default)]
    max_volume_currency: Option<String>,
    #[serde(default)]
    max_volume_rate: Option<f64>,
    #[serde(default)]
    listing_count: Option<i64>,
    #[serde(default)]
    corrupted: Option<bool>,
    #[serde(default)]
    level_required: Option<i64>,
    #[serde(default)]
    implicit_modifiers: Option<Value>,
    #[serde(default)]
    explicit_modifiers: Option<Value>,
    #[serde(default)]
    granted_skill_modifiers: Option<Value>,
    #[serde(default)]
    property_modifiers: Option<Value>,
    #[serde(default)]
    requirement_modifiers: Option<Value>,
    #[serde(default)]
    utility_modifiers: Option<Value>,
    #[serde(default)]
    icon: Option<String>,
    #[serde(default)]
    flavour_text: Option<String>,
    #[serde(default)]
    spark_line: Option<Value>,
    #[serde(default)]
    limited_to: Option<i64>,
    #[serde(default)]
    radius: Option<Value>,
}

#[cfg(test)]
mod tests;
