use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

use crate::{
    analytics::{AnalyticsService, ItemAnalytics, PriceHistoryRecord},
    conversion::{ConversionService, ItemValuation, PriceConversion},
    db::Database,
    error::AppError,
};

use super::attributes::MarketItemAttributes;

const PAGE_SIZE_DEFAULT: u32 = 50;
const PAGE_SIZE_MAX: u32 = 100;
const MAX_PAGE: u32 = 100_000;
const STALE_SECONDS: i64 = 24 * 60 * 60;

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MarketExplorerFilters {
    pub league_id: String,
    pub category_id: Option<String>,
    pub reference_currency: Option<String>,
    pub search: Option<String>,
    pub min_value: Option<f64>,
    pub max_value: Option<f64>,
    pub min_listings: Option<i64>,
    pub freshness: Option<String>,
    pub sort_by: Option<String>,
    pub sort_direction: Option<String>,
    pub page: Option<u32>,
    pub page_size: Option<u32>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MarketExplorerItem {
    pub item_id: String,
    pub item_name: String,
    pub base_type: Option<String>,
    pub category_id: String,
    pub category_name: String,
    pub league_id: String,
    pub primary_value: f64,
    pub reference_currency: Option<String>,
    pub listing_count: Option<i64>,
    pub observed_at: i64,
    pub freshness: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MarketExplorerPage {
    pub items: Vec<MarketExplorerItem>,
    pub page: u32,
    pub page_size: u32,
    pub total_records: i64,
    pub total_pages: u32,
    pub reference_currencies: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MarketItemHistory {
    pub snapshot_id: i64,
    pub observed_at: i64,
    pub primary_value: f64,
    pub reference_currency: Option<String>,
    pub listing_count: Option<i64>,
    pub conversion: Option<PriceConversion>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MarketItemDetail {
    pub item_id: String,
    pub item_name: String,
    pub base_type: Option<String>,
    pub category_id: String,
    pub category_name: String,
    pub league_id: String,
    pub current_valuation: Option<ItemValuation>,
    pub analytics: ItemAnalytics,
    pub history: Vec<MarketItemHistory>,
    pub attributes: MarketItemAttributes,
}

#[derive(Clone)]
pub struct MarketExplorerService {
    database: Database,
}

impl MarketExplorerService {
    pub fn new(database: Database) -> Self {
        Self { database }
    }

    pub async fn search(
        &self,
        filters: MarketExplorerFilters,
    ) -> Result<MarketExplorerPage, AppError> {
        validate_league(&filters.league_id)?;
        let page = filters.page.unwrap_or(1).clamp(1, MAX_PAGE);
        let page_size = filters
            .page_size
            .unwrap_or(PAGE_SIZE_DEFAULT)
            .clamp(1, PAGE_SIZE_MAX);
        let min_value = validate_optional_number(filters.min_value, "minimum valuation")?;
        let max_value = validate_optional_number(filters.max_value, "maximum valuation")?;
        if min_value.zip(max_value).is_some_and(|(min, max)| min > max) {
            return Err(AppError::InvalidSetting(
                "minimum valuation must not exceed maximum valuation".into(),
            ));
        }
        if filters.min_listings.is_some_and(|value| value < 0) {
            return Err(AppError::InvalidSetting(
                "minimum listings must be non-negative".into(),
            ));
        }
        if filters.reference_currency.as_ref().is_some_and(|value| {
            value.trim().is_empty() || value.len() > 80 || value.contains('\0')
        }) {
            return Err(AppError::InvalidSetting(
                "invalid reference currency".into(),
            ));
        }
        let freshness = filters.freshness.as_deref().unwrap_or("all");
        if !matches!(freshness, "all" | "available" | "stale" | "unavailable") {
            return Err(AppError::InvalidSetting(
                "freshness must be all, available, stale, or unavailable".into(),
            ));
        }
        let sort_by = filters.sort_by.as_deref().unwrap_or("name");
        let sort_direction = filters.sort_direction.as_deref().unwrap_or("asc");
        if !matches!(
            sort_by,
            "name"
                | "lowestValue"
                | "highestValue"
                | "highestListings"
                | "lowestListings"
                | "recent"
        ) {
            return Err(AppError::InvalidSetting(
                "unsupported market explorer sort".into(),
            ));
        }
        if filters.reference_currency.is_none()
            && (matches!(sort_by, "lowestValue" | "highestValue")
                || min_value.is_some()
                || max_value.is_some())
        {
            return Err(AppError::InvalidSetting(
                "select a reference currency before sorting or filtering by valuation".into(),
            ));
        }
        if !matches!(sort_direction, "asc" | "desc") {
            return Err(AppError::InvalidSetting(
                "sort direction must be asc or desc".into(),
            ));
        }
        if let Some(category) = filters.category_id.as_deref() {
            validate_category(category)?;
            let valid: bool = sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM market_categories WHERE category_id=? AND collection_type='stash' AND enabled=1)")
                .bind(category).fetch_one(&self.database.pool).await?;
            if !valid {
                return Err(AppError::InvalidSetting(
                    "unknown, disabled, or non-stash category".into(),
                ));
            }
        }
        let league_exists: bool =
            sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM leagues WHERE league_id=?)")
                .bind(&filters.league_id)
                .fetch_one(&self.database.pool)
                .await?;
        if !league_exists {
            return Err(AppError::InvalidSetting("unknown league identifier".into()));
        }

        let (where_clause, search) = build_where_clause(&filters, freshness, min_value, max_value);
        let count_sql = format!("SELECT COUNT(*) FROM current_market_prices p JOIN market_items i ON i.item_id=p.item_id JOIN market_categories c ON c.category_id=p.category_id WHERE {where_clause}");
        let mut count_query = sqlx::query_scalar::<_, i64>(&count_sql).bind(&filters.league_id);
        if let Some(category) = filters.category_id.as_deref() {
            count_query = count_query.bind(category);
        }
        if let Some(currency) = filters.reference_currency.as_deref() {
            count_query = count_query.bind(currency);
        }
        if let Some(search) = search.as_deref() {
            count_query = count_query.bind(search).bind(search);
        }
        if let Some(value) = min_value {
            count_query = count_query.bind(value);
        }
        if let Some(value) = max_value {
            count_query = count_query.bind(value);
        }
        if let Some(value) = filters.min_listings {
            count_query = count_query.bind(value);
        }
        if freshness != "all" {
            count_query = count_query
                .bind(now_seconds())
                .bind(now_seconds() - STALE_SECONDS)
                .bind(freshness);
        }
        let total_records = count_query.fetch_one(&self.database.pool).await?;

        let order = sort_expression(sort_by, sort_direction);
        let sql = format!("SELECT p.item_id,i.item_name,i.base_type,p.category_id,c.display_name,p.league_id,p.primary_value,p.reference_currency,p.listing_count,CAST(strftime('%s',p.observed_at) AS INTEGER) AS observed_at,CASE WHEN CAST(strftime('%s',p.observed_at) AS INTEGER) IS NULL OR CAST(strftime('%s',p.observed_at) AS INTEGER)>? THEN 'unavailable' WHEN CAST(strftime('%s',p.observed_at) AS INTEGER)>=? THEN 'available' ELSE 'stale' END AS freshness FROM current_market_prices p JOIN market_items i ON i.item_id=p.item_id JOIN market_categories c ON c.category_id=p.category_id WHERE {where_clause} ORDER BY {order}, p.item_id ASC LIMIT ? OFFSET ?");
        let now = now_seconds();
        let mut query = sqlx::query_as::<
            _,
            (
                String,
                String,
                Option<String>,
                String,
                String,
                String,
                f64,
                Option<String>,
                Option<i64>,
                i64,
                String,
            ),
        >(&sql)
        .bind(now)
        .bind(now - STALE_SECONDS)
        .bind(&filters.league_id);
        if let Some(category) = filters.category_id.as_deref() {
            query = query.bind(category);
        }
        if let Some(currency) = filters.reference_currency.as_deref() {
            query = query.bind(currency);
        }
        if let Some(search) = search.as_deref() {
            query = query.bind(search).bind(search);
        }
        if let Some(value) = min_value {
            query = query.bind(value);
        }
        if let Some(value) = max_value {
            query = query.bind(value);
        }
        if let Some(value) = filters.min_listings {
            query = query.bind(value);
        }
        if freshness != "all" {
            query = query.bind(now).bind(now - STALE_SECONDS).bind(freshness);
        }
        let offset = (page - 1).saturating_mul(page_size);
        let items = query
            .bind(page_size)
            .bind(offset)
            .fetch_all(&self.database.pool)
            .await?
            .into_iter()
            .map(
                |(
                    item_id,
                    item_name,
                    base_type,
                    category_id,
                    category_name,
                    league_id,
                    primary_value,
                    reference_currency,
                    listing_count,
                    observed_at,
                    freshness,
                )| MarketExplorerItem {
                    item_id,
                    item_name,
                    base_type,
                    category_id,
                    category_name,
                    league_id,
                    primary_value,
                    reference_currency,
                    listing_count,
                    observed_at,
                    freshness,
                },
            )
            .collect::<Vec<_>>();
        let total_pages = if total_records == 0 {
            0
        } else {
            ((total_records as u64 + u64::from(page_size) - 1) / u64::from(page_size))
                .min(u64::from(u32::MAX)) as u32
        };
        let reference_currencies: Vec<String> = sqlx::query_scalar("SELECT DISTINCT p.reference_currency FROM current_market_prices p JOIN market_categories c ON c.category_id=p.category_id WHERE p.league_id=? AND c.enabled=1 AND c.collection_type='stash' AND p.reference_currency IS NOT NULL ORDER BY p.reference_currency")
            .bind(&filters.league_id).fetch_all(&self.database.pool).await?;
        Ok(MarketExplorerPage {
            items,
            page,
            page_size,
            total_records,
            total_pages,
            reference_currencies,
        })
    }

    pub async fn detail(
        &self,
        item_id: &str,
        league_id: &str,
        category_id: &str,
        target_currency_id: Option<&str>,
    ) -> Result<Option<MarketItemDetail>, AppError> {
        validate_league(league_id)?;
        validate_category(category_id)?;
        if item_id.trim().is_empty() || item_id.len() > 200 || item_id.chars().any(char::is_control)
        {
            return Err(AppError::InvalidSetting("invalid item identifier".into()));
        }
        let identity = sqlx::query_as::<_, (String,String,Option<String>,String,String,Option<String>,Option<String>,Option<String>,i64)>("SELECT i.item_id,i.item_name,i.base_type,c.category_id,c.display_name,i.metadata_json,'poe_ninja',CASE WHEN i.metadata_json IS NULL THEN NULL ELSE i.updated_at END,CASE WHEN i.metadata_json IS NOT NULL AND CAST(strftime('%s',i.updated_at) AS INTEGER)>=CAST(strftime('%s','now') AS INTEGER)-86400 THEN 1 ELSE 0 END FROM market_items i JOIN market_categories c ON c.category_id=i.category_id JOIN current_market_prices p ON p.item_id=i.item_id WHERE i.item_id=? AND p.league_id=? AND p.category_id=? AND c.collection_type='stash'")
            .bind(item_id).bind(league_id).bind(category_id).fetch_optional(&self.database.pool).await?;
        let Some((
            item_id,
            item_name,
            base_type,
            category_id,
            category_name,
            metadata,
            source_id,
            metadata_updated_at,
            metadata_fresh,
        )) = identity
        else {
            return Ok(None);
        };
        let attributes = attributes_for_identity(
            item_id.clone(),
            item_name.clone(),
            base_type.clone(),
            category_id.clone(),
            league_id.to_owned(),
            source_id,
            metadata.as_deref(),
            metadata_updated_at,
            metadata_fresh != 0,
        )?;
        let current_valuation = ConversionService::new(self.database.clone())
            .current_valuation(&item_id, league_id, &category_id, target_currency_id)
            .await?;
        let analytics = AnalyticsService::new(self.database.clone())
            .item_analytics(&item_id, league_id, &category_id, 365, 7)
            .await?;
        let records = self
            .database
            .price_history_records(&item_id, league_id, Some(&category_id), None, None, 1000, 0)
            .await?;
        let converted = if let Some(target) = target_currency_id {
            ConversionService::new(self.database.clone())
                .historical_valuations(
                    &item_id,
                    league_id,
                    &category_id,
                    target,
                    None,
                    None,
                    1000,
                    0,
                )
                .await?
        } else {
            Vec::new()
        };
        let converted_by_id = converted
            .into_iter()
            .map(|row| (row.snapshot_id, row.conversion))
            .collect::<std::collections::HashMap<_, _>>();
        let history = records
            .into_iter()
            .map(|row| {
                let conversion = converted_by_id.get(&row.snapshot_id).cloned().flatten();
                history_point(row, conversion)
            })
            .collect();
        Ok(Some(MarketItemDetail {
            item_id,
            item_name,
            base_type,
            category_id,
            category_name,
            league_id: league_id.into(),
            current_valuation,
            analytics,
            history,
            attributes,
        }))
    }

    pub async fn attributes(
        &self,
        item_id: &str,
        league_id: &str,
        category_id: &str,
    ) -> Result<Option<MarketItemAttributes>, AppError> {
        validate_league(league_id)?;
        validate_category(category_id)?;
        if item_id.trim().is_empty() || item_id.len() > 200 || item_id.chars().any(char::is_control)
        {
            return Err(AppError::InvalidSetting("invalid item identifier".into()));
        }
        let identity = sqlx::query_as::<_, (String, String, Option<String>, Option<String>, Option<String>, Option<String>, i64)>(
            "SELECT i.item_id,i.item_name,i.base_type,i.metadata_json,'poe_ninja',CASE WHEN i.metadata_json IS NULL THEN NULL ELSE i.updated_at END,CASE WHEN i.metadata_json IS NOT NULL AND CAST(strftime('%s',i.updated_at) AS INTEGER)>=CAST(strftime('%s','now') AS INTEGER)-86400 THEN 1 ELSE 0 END FROM market_items i JOIN current_market_prices p ON p.item_id=i.item_id WHERE i.item_id=? AND p.league_id=? AND p.category_id=? AND i.category_id=?",
        )
        .bind(item_id)
        .bind(league_id)
        .bind(category_id)
        .bind(category_id)
        .fetch_optional(&self.database.pool)
        .await?;
        let Some((id, name, base, metadata, source_id, updated_at, metadata_fresh)) = identity
        else {
            return Ok(None);
        };
        Ok(Some(attributes_for_identity(
            id,
            name,
            base,
            category_id.to_owned(),
            league_id.to_owned(),
            source_id,
            metadata.as_deref(),
            updated_at,
            metadata_fresh != 0,
        )?))
    }
}

fn attributes_for_identity(
    item_id: String,
    item_name: String,
    base_type: Option<String>,
    category_id: String,
    league_id: String,
    source_id: Option<String>,
    metadata: Option<&str>,
    observed_at: Option<String>,
    fresh: bool,
) -> Result<MarketItemAttributes, AppError> {
    let freshness = if observed_at.is_none() {
        "unavailable"
    } else if fresh {
        "available"
    } else {
        "stale"
    };
    Ok(MarketItemAttributes::from_stored(
        item_id,
        item_name,
        base_type,
        category_id,
        league_id,
        source_id,
        metadata,
        observed_at,
        freshness.into(),
    ))
}

fn build_where_clause(
    filters: &MarketExplorerFilters,
    freshness: &str,
    min_value: Option<f64>,
    max_value: Option<f64>,
) -> (String, Option<String>) {
    let mut conditions = vec![
        "p.league_id=?".to_owned(),
        "c.enabled=1".into(),
        "c.collection_type='stash'".into(),
        "p.primary_value<1.0e308".into(),
    ];
    if filters.category_id.is_some() {
        conditions.push("p.category_id=?".into());
    }
    if filters.reference_currency.is_some() {
        conditions.push("p.reference_currency=?".into());
    }
    let search = filters
        .search
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(|value| {
            let escaped = value
                .replace('\\', "\\\\")
                .replace('%', "\\%")
                .replace('_', "\\_");
            format!("%{escaped}%")
        });
    if search.is_some() {
        conditions.push("(i.item_name LIKE ? ESCAPE '\\' COLLATE NOCASE OR COALESCE(i.base_type,'') LIKE ? ESCAPE '\\' COLLATE NOCASE)".into());
    }
    if min_value.is_some() {
        conditions.push("p.primary_value>=?".into());
    }
    if max_value.is_some() {
        conditions.push("p.primary_value<=?".into());
    }
    if filters.min_listings.is_some() {
        conditions.push("p.listing_count>=?".into());
    }
    if freshness != "all" {
        conditions.push("(CASE WHEN CAST(strftime('%s',p.observed_at) AS INTEGER) IS NULL OR CAST(strftime('%s',p.observed_at) AS INTEGER)>? THEN 'unavailable' WHEN CAST(strftime('%s',p.observed_at) AS INTEGER)>=? THEN 'available' ELSE 'stale' END)=?".into());
    }
    (conditions.join(" AND "), search)
}

fn sort_expression(sort: &str, direction: &str) -> &'static str {
    match (sort, direction) {
        ("name", "desc") => "i.item_name COLLATE NOCASE DESC",
        ("lowestValue", "desc") => "p.primary_value DESC",
        ("lowestValue", _) => "p.primary_value ASC",
        ("highestValue", "asc") => "p.primary_value ASC",
        ("highestValue", _) => "p.primary_value DESC",
        ("highestListings", "asc") => "p.listing_count IS NULL ASC, p.listing_count ASC",
        ("highestListings", _) => "p.listing_count IS NULL ASC, p.listing_count DESC",
        ("lowestListings", "desc") => "p.listing_count IS NULL ASC, p.listing_count DESC",
        ("lowestListings", _) => "p.listing_count IS NULL ASC, p.listing_count ASC",
        ("recent", "asc") => "p.observed_at ASC",
        ("recent", _) => "p.observed_at DESC",
        (_, "desc") => "i.item_name COLLATE NOCASE DESC",
        _ => "i.item_name COLLATE NOCASE ASC",
    }
}

fn validate_league(value: &str) -> Result<(), AppError> {
    if value.trim().is_empty() || value.len() > 200 || value.contains('\0') {
        return Err(AppError::InvalidSetting("invalid league identifier".into()));
    }
    Ok(())
}

fn validate_category(value: &str) -> Result<(), AppError> {
    if value.trim().is_empty()
        || value.len() > 80
        || !value
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_')
    {
        return Err(AppError::InvalidSetting(
            "invalid category identifier".into(),
        ));
    }
    Ok(())
}

fn validate_optional_number(value: Option<f64>, name: &str) -> Result<Option<f64>, AppError> {
    if value.is_some_and(|n| !n.is_finite() || n < 0.0) {
        return Err(AppError::InvalidSetting(format!(
            "{name} must be a finite non-negative number"
        )));
    }
    Ok(value)
}

fn history_point(
    record: PriceHistoryRecord,
    conversion: Option<PriceConversion>,
) -> MarketItemHistory {
    MarketItemHistory {
        snapshot_id: record.snapshot_id,
        observed_at: record.source_observed_at,
        primary_value: record.primary_value,
        reference_currency: record.reference_currency,
        listing_count: record.listing_count,
        conversion,
    }
}

fn now_seconds() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs() as i64
}
