use serde::Serialize;
use serde_json::{json, Value};

use crate::{
    analytics::AnalyticsService,
    conversion::ConversionService,
    dashboard::DashboardService,
    db::{CollectionStatus, Database},
    error::AppError,
    market_explorer::MarketExplorerService,
    permissions::{ClientIdentity, PermissionService},
};

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct ToolExecution {
    pub tool_name: String,
    pub summary: String,
    pub data: Value,
    pub observed_at: Option<i64>,
    pub quality_status: String,
}

pub(super) async fn execute(
    database: &Database,
    permissions: &PermissionService,
    identity: &ClientIdentity,
    name: &str,
    args: &Value,
) -> Result<ToolExecution, AppError> {
    let permission = required_permission(name)?;
    if !permissions.authorize(identity, permission).await? {
        return Err(AppError::InvalidSetting(format!(
            "assistant is not permitted to use {name}"
        )));
    }
    let analytics = AnalyticsService::new(database.clone());
    let conversion = ConversionService::new(database.clone());
    let dashboard = DashboardService::new(database.clone());
    let mut observed_at = None;
    let mut quality = "available";
    let data = match name {
        "get_leagues" => json!(database.leagues(false).await?),
        "get_market_overview" => {
            let league = required_str(args, "leagueId")?;
            validate_id(league, "leagueId")?;
            let categories = database.market_categories(false).await?;
            let source = database.source_health().await?;
            let (items, rates) = database.market_summary_counts(league).await?;
            observed_at = source
                .last_successful_collection
                .as_deref()
                .and_then(parse_timestamp);
            quality = freshness(observed_at);
            json!({"leagueId":league,"categories":categories,"source":{"sourceId":source.source_id,"name":source.name,"enabled":source.enabled,"healthStatus":source.health_status},"lastSuccessfulCollection":source.last_successful_collection,"collectedItemCount":items,"availableCurrencyRateCount":rates,"dataFreshness":quality})
        }
        "search_market_items" => {
            let league = required_str(args, "leagueId")?;
            let category = required_str(args, "categoryId")?;
            let query = required_str(args, "query")?;
            validate_id(league, "leagueId")?;
            validate_id(category, "categoryId")?;
            if query.trim().is_empty() || query.len() > 200 {
                return Err(invalid("query must contain 1 to 200 characters"));
            }
            let rows = conversion
                .search_items(
                    league,
                    category,
                    query,
                    optional_u32(args, "limit").unwrap_or(50).clamp(1, 250),
                )
                .await?;
            observed_at = rows
                .iter()
                .filter_map(|r| parse_timestamp(&r.observed_at))
                .max();
            quality = freshness(observed_at);
            json!(rows)
        }
        "find_tracked_items" => {
            let query = required_str(args, "query")?;
            if query.trim().is_empty() || query.len() > 200 {
                return Err(invalid("query must contain 1 to 200 characters"));
            }
            let matches = crate::watchlists::WatchlistService::new(database.clone())
                .find_tracked_items(
                    query,
                    optional_u32(args, "limit").unwrap_or(25).clamp(1, 100),
                )
                .await?;
            quality = if matches.is_empty() {
                "unavailableSourceData"
            } else {
                "available"
            };
            json!({"query":query,"matchCount":matches.len(),"matches":matches})
        }
        "get_item_attributes" => {
            let (item, league, category) = item_args(args)?;
            let attributes = MarketExplorerService::new(database.clone())
                .attributes(item, league, category)
                .await?
                .ok_or_else(|| {
                    AppError::InvalidSetting(
                        "item not found in the requested league and category".into(),
                    )
                })?;
            observed_at = attributes.observed_at.as_deref().and_then(parse_timestamp);
            quality = if attributes.metadata_available {
                freshness(observed_at)
            } else {
                "unavailable"
            };
            json!(attributes)
        }
        "get_item_price" | "get_item_valuation" | "convert_item_price" => {
            let (item, league, category) = item_args(args)?;
            let target = if name == "convert_item_price" {
                Some(required_str(args, "targetCurrencyId")?)
            } else {
                optional_str(args, "displayCurrencyId")
            };
            if let Some(target) = target {
                validate_id(target, "currencyId")?;
            }
            let value = conversion
                .current_valuation(item, league, category, target)
                .await?;
            observed_at = value.as_ref().map(|x| x.item_observed_at);
            quality = value
                .as_ref()
                .and_then(|x| x.conversion.as_ref())
                .map(|x| x.quality_status.as_str())
                .unwrap_or_else(|| freshness(observed_at));
            json!(value)
        }
        "get_currency_rates" => {
            let league = required_str(args, "leagueId")?;
            validate_id(league, "leagueId")?;
            let category = optional_str(args, "categoryId");
            let query = optional_str(args, "search").unwrap_or("");
            let limit = optional_u32(args, "limit").unwrap_or(100).clamp(1, 250);
            let rows = if let Some(category) = category {
                analytics.currencies(league, category, query, limit).await?
            } else {
                let categories = database
                    .market_categories(true)
                    .await?
                    .into_iter()
                    .filter(|item| item.collection_type == "exchange")
                    .map(|item| item.id)
                    .collect::<Vec<_>>();
                let mut combined = Vec::new();
                for category in categories {
                    combined.extend(
                        analytics
                            .currencies(league, &category, query, limit)
                            .await?,
                    );
                }
                combined.sort_by(|a, b| b.observed_at.cmp(&a.observed_at));
                combined.truncate(limit as usize);
                combined
            };
            observed_at = rows
                .iter()
                .filter_map(|x| parse_timestamp(&x.observed_at))
                .max();
            quality = freshness(observed_at);
            json!(rows)
        }
        "discover_currencies" => {
            let league = required_str(args, "leagueId")?;
            validate_id(league, "leagueId")?;
            let rows = conversion.discover_currencies(league).await?;
            observed_at = rows.iter().map(|x| x.observed_at).max();
            quality = freshness(observed_at);
            json!(rows)
        }
        "get_price_history" => {
            let item = required_str(args, "itemId")?;
            let league = required_str(args, "leagueId")?;
            validate_id(item, "itemId")?;
            validate_id(league, "leagueId")?;
            validate_range(args)?;
            let rows = database
                .price_history_records(
                    item,
                    league,
                    optional_str(args, "categoryId"),
                    optional_i64(args, "from"),
                    optional_i64(args, "to"),
                    optional_u32(args, "limit").unwrap_or(500).clamp(1, 1000),
                    0,
                )
                .await?;
            observed_at = rows.iter().map(|x| x.source_observed_at).max();
            quality = freshness(observed_at);
            json!(rows)
        }
        "get_currency_history" => {
            let currency = required_str(args, "currencyId")?;
            let league = required_str(args, "leagueId")?;
            validate_id(currency, "currencyId")?;
            validate_id(league, "leagueId")?;
            validate_range(args)?;
            let rows = database
                .currency_history_records(
                    currency,
                    league,
                    optional_str(args, "categoryId"),
                    optional_i64(args, "from"),
                    optional_i64(args, "to"),
                    optional_u32(args, "limit").unwrap_or(500).clamp(1, 1000),
                    0,
                )
                .await?;
            observed_at = rows.iter().map(|x| x.source_observed_at).max();
            quality = freshness(observed_at);
            json!(rows)
        }
        "get_market_trends" | "get_item_volatility" => {
            let (item, league, category) = item_args(args)?;
            let result = analytics
                .item_analytics(
                    item,
                    league,
                    category,
                    optional_u32(args, "chartDays").unwrap_or(30),
                    optional_u32(args, "averageDays").unwrap_or(7),
                )
                .await?;
            observed_at = result.data_quality.latest_observation_at;
            quality = if name == "get_item_volatility" {
                status_name(result.volatility.status)
            } else {
                "calculated"
            };
            if name == "get_item_volatility" {
                json!({"itemId":result.item_id,"volatility":result.volatility,"dataQuality":result.data_quality})
            } else {
                json!(result)
            }
        }
        "convert_historical_item_price" => {
            let (item, league, category) = item_args(args)?;
            let currency = required_str(args, "currencyId")?;
            validate_id(currency, "currencyId")?;
            validate_range(args)?;
            let rows = conversion
                .historical_valuations(
                    item,
                    league,
                    category,
                    currency,
                    optional_i64(args, "from"),
                    optional_i64(args, "to"),
                    optional_u32(args, "limit").unwrap_or(500).clamp(1, 500),
                    0,
                )
                .await?;
            observed_at = rows.iter().map(|x| x.item_observed_at).max();
            quality = freshness(observed_at);
            json!(rows)
        }
        "get_data_sources" => {
            let source = database.source_health().await?;
            let categories = database.market_categories(false).await?;
            observed_at = source
                .last_successful_collection
                .as_deref()
                .and_then(parse_timestamp);
            quality = freshness(observed_at);
            json!({"sourceId":source.source_id,"name":source.name,"enabled":source.enabled,"healthStatus":source.health_status,"lastSuccessfulCollection":source.last_successful_collection,"categories":categories})
        }
        "get_collection_status" => {
            let status = database.collection_status().await?;
            observed_at = status
                .source
                .last_successful_collection
                .as_deref()
                .and_then(parse_timestamp);
            quality = freshness(observed_at);
            safe_collection_status(status)
        }
        "get_dashboard_summary" => {
            let league = required_str(args, "leagueId")?;
            validate_id(league, "leagueId")?;
            let row = dashboard.summary(league).await?;
            observed_at = row.latest_observation_at;
            quality = status_name(row.freshness);
            json!(row)
        }
        "get_dashboard_activity" => {
            let league = required_str(args, "leagueId")?;
            validate_id(league, "leagueId")?;
            let rows = dashboard
                .activity(league, optional_u32(args, "days").unwrap_or(7))
                .await?;
            json!(rows)
        }
        "get_market_movers" => {
            let league = required_str(args, "leagueId")?;
            validate_id(league, "leagueId")?;
            let rows = dashboard
                .movers(league, optional_u32(args, "windowDays").unwrap_or(7))
                .await?;
            observed_at = rows
                .increases
                .iter()
                .chain(rows.decreases.iter())
                .map(|x| x.observed_at)
                .max();
            json!(rows)
        }
        "get_dashboard_currency_summary" => {
            let league = required_str(args, "leagueId")?;
            validate_id(league, "leagueId")?;
            let rows = dashboard.currency_summary(league).await?;
            observed_at = rows.iter().map(|x| x.observed_at).max();
            quality = freshness(observed_at);
            json!(rows)
        }
        _ => return Err(invalid("unknown assistant tool")),
    };
    Ok(ToolExecution {
        tool_name: name.to_owned(),
        summary: summarize(name, &data),
        data,
        observed_at,
        quality_status: quality.to_owned(),
    })
}

fn required_permission(name: &str) -> Result<&'static str, AppError> {
    match name {
        "get_leagues"
        | "get_market_overview"
        | "search_market_items"
        | "get_item_attributes"
        | "get_item_price"
        | "get_item_valuation"
        | "convert_item_price"
        | "get_currency_rates"
        | "discover_currencies" => Ok("market.read"),
        "get_price_history" | "get_currency_history" | "convert_historical_item_price" => {
            Ok("market.history.read")
        }
        "get_market_trends"
        | "get_item_volatility"
        | "get_market_movers"
        | "get_dashboard_currency_summary" => Ok("market.analytics.read"),
        "find_tracked_items" => Ok("watchlist.read"),
        "get_data_sources" => Ok("sources.read"),
        "get_collection_status" | "get_dashboard_summary" | "get_dashboard_activity" => {
            Ok("collection.status.read")
        }
        _ => Err(invalid("unknown assistant tool")),
    }
}

fn summarize(name: &str, data: &Value) -> String {
    match name {
        "get_leagues" => format!(
            "{} locally known leagues",
            data.as_array().map_or(0, Vec::len)
        ),
        "search_market_items" => format!(
            "{} matching market items",
            data.as_array().map_or(0, Vec::len)
        ),
        "find_tracked_items" => format!(
            "{} matching tracked items across saved leagues",
            data.get("matchCount").and_then(Value::as_u64).unwrap_or(0)
        ),
        "get_item_attributes" => {
            "Locally collected item source attributes and modifier groups".into()
        }
        "get_price_history" | "get_currency_history" => format!(
            "{} historical observations",
            data.as_array().map_or(0, Vec::len)
        ),
        "get_collection_status" => "Latest local collection status and recent jobs".into(),
        "get_market_trends" | "get_item_volatility" => {
            "Calculated from saved market observations".into()
        }
        "get_data_sources" => "Local source health and supported categories".into(),
        _ => "Retrieved from THOTH's local market database".into(),
    }
}

fn safe_collection_status(status: CollectionStatus) -> Value {
    let jobs=status.jobs.into_iter().map(|job|json!({"jobId":job.job_id,"sourceId":job.source_id,"leagueId":job.league_id,"startedAt":job.started_at,"completedAt":job.completed_at,"status":job.status,"recordsRetrieved":job.records_retrieved,"recordsStored":job.records_stored,"hasFailure":job.failure_information.is_some()})).collect::<Vec<_>>();
    let logs=status.recent_logs.into_iter().map(|log|json!({"logId":log.log_id,"loggedAt":log.logged_at,"jobId":log.job_id,"leagueId":log.league_id,"categoryId":log.category_id,"eventType":log.event_type,"status":log.status})).collect::<Vec<_>>();
    json!({"source":{"sourceId":status.source.source_id,"name":status.source.name,"enabled":status.source.enabled,"healthStatus":status.source.health_status,"lastSuccessfulCollection":status.source.last_successful_collection,"lastAttemptedCollection":status.source.last_attempted_collection},"jobs":jobs,"recentLogs":logs})
}

fn item_args(args: &Value) -> Result<(&str, &str, &str), AppError> {
    let item = required_str(args, "itemId")?;
    let league = required_str(args, "leagueId")?;
    let category = required_str(args, "categoryId")?;
    validate_id(item, "itemId")?;
    validate_id(league, "leagueId")?;
    validate_id(category, "categoryId")?;
    Ok((item, league, category))
}
fn required_str<'a>(args: &'a Value, key: &str) -> Result<&'a str, AppError> {
    args.get(key)
        .and_then(Value::as_str)
        .ok_or_else(|| invalid(&format!("{key} is required")))
}
fn optional_str<'a>(args: &'a Value, key: &str) -> Option<&'a str> {
    args.get(key).and_then(Value::as_str)
}
fn optional_u32(args: &Value, key: &str) -> Option<u32> {
    args.get(key)
        .and_then(Value::as_u64)
        .and_then(|x| u32::try_from(x).ok())
}
fn optional_i64(args: &Value, key: &str) -> Option<i64> {
    args.get(key).and_then(Value::as_i64)
}
fn validate_id(value: &str, label: &str) -> Result<(), AppError> {
    if value.trim().is_empty() || value.len() > 200 || value.contains('\0') {
        Err(invalid(&format!(
            "{label} must contain 1 to 200 valid characters"
        )))
    } else {
        Ok(())
    }
}
fn validate_range(args: &Value) -> Result<(), AppError> {
    let from = optional_i64(args, "from");
    let to = optional_i64(args, "to");
    if from.is_some_and(|x| x < 0)
        || to.is_some_and(|x| x < 0)
        || from.zip(to).is_some_and(|(a, b)| a > b)
    {
        Err(invalid(
            "time bounds must be non-negative and from must not exceed to",
        ))
    } else {
        Ok(())
    }
}
fn parse_timestamp(value: &str) -> Option<i64> {
    value.parse::<i64>().ok().or_else(|| {
        time::OffsetDateTime::parse(value, &time::format_description::well_known::Rfc3339)
            .ok()
            .map(|x| x.unix_timestamp())
    })
}
fn freshness(observed: Option<i64>) -> &'static str {
    match observed {
        None => "unavailableSourceData",
        Some(at) if now_seconds().saturating_sub(at) > 86_400 => "stale",
        Some(_) => "available",
    }
}
fn status_name(status: crate::analytics::AnalyticsStatus) -> &'static str {
    match status {
        crate::analytics::AnalyticsStatus::Available => "available",
        crate::analytics::AnalyticsStatus::Stale => "stale",
        crate::analytics::AnalyticsStatus::InsufficientObservations => "insufficientObservations",
        crate::analytics::AnalyticsStatus::UnavailableSourceData => "unavailableSourceData",
    }
}
fn now_seconds() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs() as i64
}
fn invalid(message: &str) -> AppError {
    AppError::InvalidSetting(message.to_owned())
}

#[cfg(test)]
mod item_attributes_tool_tests {
    use super::required_permission;

    #[test]
    fn item_attributes_use_the_existing_market_read_permission() {
        assert_eq!(
            required_permission("get_item_attributes").unwrap(),
            "market.read"
        );
    }
}
