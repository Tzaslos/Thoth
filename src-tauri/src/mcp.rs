use std::sync::Arc;

use rmcp::schemars::{self, JsonSchema};
use rmcp::{
    handler::server::{router::tool::ToolRouter, wrapper::Parameters},
    model::{
        Implementation, ListResourcesResult, PaginatedRequestParams, ReadResourceRequestParams,
        ReadResourceResponse, ReadResourceResult, Resource, ResourceContents, ServerCapabilities,
        ServerConfig,
    },
    service::RequestContext,
    tool, tool_handler, tool_router,
    transport::streamable_http_server::{
        session::local::LocalSessionManager, StreamableHttpServerConfig, StreamableHttpService,
    },
    ErrorData as McpError, Json, ServerHandler,
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sqlx::Row;
use tokio_util::sync::CancellationToken;

use crate::{
    analytics::AnalyticsService,
    collection::{CollectionRequest, CollectionService},
    conversion::{ConversionService, CurrencyOption},
    db::{CollectionStatus, Database},
    market_explorer::MarketExplorerService,
    permissions::{self, ClientIdentity, PermissionService},
};

#[derive(Debug, Clone, Copy)]
pub enum McpMode {
    Stdio,
    Http { port: u16 },
}

#[derive(Clone)]
pub struct McpServer {
    database: Database,
    analytics: AnalyticsService,
    conversion: ConversionService,
    permissions: PermissionService,
    stdio_client_id: Option<String>,
    collector: Option<Arc<CollectionService>>,
    tool_router: ToolRouter<Self>,
}

impl McpServer {
    fn new(
        database: Database,
        collector: Option<Arc<CollectionService>>,
        allow_stdio_identity: bool,
    ) -> Self {
        Self {
            analytics: AnalyticsService::new(database.clone()),
            conversion: ConversionService::new(database.clone()),
            permissions: PermissionService::new(database.clone()),
            stdio_client_id: allow_stdio_identity
                .then(|| std::env::var("THOTH_MCP_CLIENT_ID").ok())
                .flatten(),
            collector,
            database,
            tool_router: Self::tool_router(),
        }
    }
}

#[derive(Debug, Clone, Serialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
struct ToolOutput {
    source_id: String,
    observation_timestamp: Option<i64>,
    quality_status: String,
    data: Value,
}

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
struct LeagueInput {
    league_id: String,
}

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
struct SearchItemsInput {
    league_id: String,
    query: String,
    category_id: String,
    #[serde(default)]
    limit: Option<u32>,
}

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
struct ItemInput {
    item_id: String,
    league_id: String,
    category_id: String,
}

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
struct ValuationInput {
    item_id: String,
    league_id: String,
    category_id: String,
    #[serde(default)]
    display_currency_id: Option<String>,
}

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
struct ConvertPriceInput {
    item_id: String,
    league_id: String,
    category_id: String,
    target_currency_id: String,
}

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
struct CurrencyInput {
    league_id: String,
    currency_id: String,
    #[serde(default)]
    category_id: Option<String>,
    #[serde(default)]
    from: Option<i64>,
    #[serde(default)]
    to: Option<i64>,
    #[serde(default)]
    limit: Option<u32>,
    #[serde(default)]
    offset: Option<u32>,
}

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
struct PriceHistoryInput {
    item_id: String,
    league_id: String,
    #[serde(default)]
    category_id: Option<String>,
    #[serde(default)]
    from: Option<i64>,
    #[serde(default)]
    to: Option<i64>,
    #[serde(default)]
    limit: Option<u32>,
    #[serde(default)]
    offset: Option<u32>,
}

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
struct TrendsInput {
    item_id: String,
    league_id: String,
    category_id: String,
    #[serde(default)]
    chart_days: Option<u32>,
    #[serde(default)]
    average_days: Option<u32>,
}

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
struct HistoricalConversionInput {
    item_id: String,
    league_id: String,
    category_id: String,
    target_currency_id: String,
    #[serde(default)]
    from: Option<i64>,
    #[serde(default)]
    to: Option<i64>,
    #[serde(default)]
    limit: Option<u32>,
    #[serde(default)]
    offset: Option<u32>,
}

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
struct MarketRefreshInput {
    league_id: String,
    #[serde(default)]
    category_ids: Option<Vec<String>>,
    #[serde(default)]
    approval_id: Option<String>,
}

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
struct WatchlistGetInput {
    watchlist_id: String,
    #[serde(default)]
    league_id: Option<String>,
    #[serde(default)]
    currency_id: Option<String>,
    #[serde(default)]
    from: Option<i64>,
    #[serde(default)]
    to: Option<i64>,
    #[serde(default)]
    membership_mode: Option<String>,
}
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
struct WatchlistManageInput {
    operation: String,
    #[serde(default)]
    watchlist_id: Option<String>,
    #[serde(default)]
    name: Option<String>,
    #[serde(default)]
    description: Option<String>,
    #[serde(default)]
    currency_id: Option<String>,
    #[serde(default)]
    notes: Option<String>,
}
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
struct WatchlistItemManageInput {
    operation: String,
    watchlist_id: String,
    #[serde(default)]
    target_watchlist_id: Option<String>,
    #[serde(default)]
    entry_id: Option<String>,
    #[serde(default)]
    item_id: Option<String>,
    #[serde(default)]
    league_id: Option<String>,
    #[serde(default)]
    category_id: Option<String>,
    #[serde(default)]
    notes: Option<String>,
    #[serde(default)]
    target_price: Option<f64>,
    #[serde(default)]
    target_currency_id: Option<String>,
    #[serde(default)]
    enabled: Option<bool>,
}
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
struct AlertsInput {
    #[serde(default)]
    watchlist_id: Option<String>,
    #[serde(default)]
    unacknowledged_only: Option<bool>,
    #[serde(default)]
    limit: Option<u32>,
}
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
struct AcknowledgeAlertsInput {
    event_ids: Vec<String>,
}
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
struct AlertRuleInput {
    #[serde(default)]
    operation: Option<String>,
    #[serde(default)]
    rule_id: Option<String>,
    #[serde(default)]
    entry_id: Option<String>,
    #[serde(default)]
    rule_type: Option<String>,
    #[serde(default)]
    threshold_value: Option<f64>,
    #[serde(default)]
    currency_id: Option<String>,
    #[serde(default)]
    comparison_window_days: Option<u32>,
    #[serde(default)]
    enabled: Option<bool>,
}
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
struct CompareItem {
    item_id: String,
    league_id: String,
    category_id: String,
}
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
struct CompareItemsInput {
    items: Vec<CompareItem>,
    #[serde(default)]
    currency_id: Option<String>,
}

#[tool_router]
impl McpServer {
    async fn require(
        &self,
        context: &RequestContext<rmcp::RoleServer>,
        permission: &str,
    ) -> Result<ClientIdentity, McpError> {
        let identity = permissions::identity_from_context(context, self.stdio_client_id.as_deref())
            .ok_or_else(|| {
                McpError::invalid_request("registered MCP client identity required", None)
            })?;
        let allowed = self
            .permissions
            .authorize(&identity, permission)
            .await
            .map_err(database_error)?;
        if !allowed {
            return Err(McpError::invalid_request(
                "client is not permitted to perform this operation",
                None,
            ));
        }
        Ok(identity)
    }

    #[tool(description = "Return locally collected leagues and their stable identifiers.")]
    async fn get_leagues(
        &self,
        context: RequestContext<rmcp::RoleServer>,
    ) -> Result<Json<ToolOutput>, McpError> {
        self.require(&context, "market.read").await?;
        let data = self.database.leagues(false).await.map_err(database_error)?;
        Ok(output(data, None, "available"))
    }

    #[tool(
        description = "Summarize locally collected market data, categories, source health, and freshness for a league."
    )]
    async fn get_market_overview(
        &self,
        Parameters(input): Parameters<LeagueInput>,
        context: RequestContext<rmcp::RoleServer>,
    ) -> Result<Json<ToolOutput>, McpError> {
        self.require(&context, "market.read").await?;
        validate_identifier(&input.league_id, "leagueId")?;
        let categories = self
            .database
            .market_categories(false)
            .await
            .map_err(database_error)?;
        let health = self
            .database
            .source_health()
            .await
            .map_err(database_error)?;
        let (item_count, rate_count) = self
            .database
            .market_summary_counts(&input.league_id)
            .await
            .map_err(database_error)?;
        let observed = health
            .last_successful_collection
            .as_deref()
            .and_then(parse_timestamp);
        let status = freshness_status(observed);
        let data = json!({
            "leagueId": input.league_id,
            "categories": categories,
            "sourceHealth": { "sourceId": health.source_id, "name": health.name, "enabled": health.enabled, "status": health.health_status },
            "lastSuccessfulCollection": health.last_successful_collection,
            "collectedItemCount": item_count,
            "availableCurrencyRateCount": rate_count,
            "dataFreshness": status,
        });
        Ok(output(data, observed, status))
    }

    #[tool(
        description = "Search locally collected items by partial name within a league and category."
    )]
    async fn search_market_items(
        &self,
        Parameters(input): Parameters<SearchItemsInput>,
        context: RequestContext<rmcp::RoleServer>,
    ) -> Result<Json<ToolOutput>, McpError> {
        self.require(&context, "market.read").await?;
        validate_identifier(&input.league_id, "leagueId")?;
        validate_identifier(&input.category_id, "categoryId")?;
        if input.query.trim().is_empty() || input.query.len() > 200 {
            return Err(invalid("query must contain 1 to 200 characters"));
        }
        let items = self
            .conversion
            .search_items(
                &input.league_id,
                &input.category_id,
                &input.query,
                input.limit.unwrap_or(50).clamp(1, 250),
            )
            .await
            .map_err(database_error)?;
        let observed = items
            .iter()
            .filter_map(|item| parse_timestamp(&item.observed_at))
            .max();
        Ok(output(items, observed, freshness_status(observed)))
    }

    #[tool(
        description = "Retrieve locally collected Path of Exile 2 item attributes, modifier groups, requirements and source metadata. Source metadata is not a specific trade listing's random rolls. Missing attributes remain unavailable; no collection or external request is triggered."
    )]
    async fn get_item_attributes(
        &self,
        Parameters(input): Parameters<ItemInput>,
        context: RequestContext<rmcp::RoleServer>,
    ) -> Result<Json<ToolOutput>, McpError> {
        self.require(&context, "market.read").await?;
        validate_identifier(&input.item_id, "itemId")?;
        validate_identifier(&input.league_id, "leagueId")?;
        validate_identifier(&input.category_id, "categoryId")?;
        let attributes = MarketExplorerService::new(self.database.clone())
            .attributes(&input.item_id, &input.league_id, &input.category_id)
            .await
            .map_err(database_error)?
            .ok_or_else(|| invalid("item not found in the requested league and category"))?;
        let observed = attributes.observed_at.as_deref().and_then(parse_timestamp);
        Ok(output(
            attributes,
            observed,
            if observed.is_some() {
                freshness_status(observed)
            } else {
                "unavailable".into()
            },
        ))
    }

    #[tool(
        description = "Return an item's original collected valuation, reference currency, listings, source, and timestamp."
    )]
    async fn get_item_price(
        &self,
        Parameters(input): Parameters<ItemInput>,
        context: RequestContext<rmcp::RoleServer>,
    ) -> Result<Json<ToolOutput>, McpError> {
        self.require(&context, "market.read").await?;
        let item = self
            .current_valuation(&input.item_id, &input.league_id, &input.category_id, None)
            .await?;
        let observed = Some(item.item_observed_at);
        Ok(output(item, observed, freshness_status(observed)))
    }

    #[tool(
        description = "Return an item's original valuation and, when requested, its converted valuation in a collected game currency."
    )]
    async fn get_item_valuation(
        &self,
        Parameters(input): Parameters<ValuationInput>,
        context: RequestContext<rmcp::RoleServer>,
    ) -> Result<Json<ToolOutput>, McpError> {
        self.require(&context, "market.read").await?;
        let item = self
            .current_valuation(
                &input.item_id,
                &input.league_id,
                &input.category_id,
                input.display_currency_id.as_deref(),
            )
            .await?;
        let observed = Some(item.item_observed_at);
        let status = item
            .conversion
            .as_ref()
            .map(|value| value.quality_status.as_str().to_owned())
            .unwrap_or_else(|| "originalOnly".into());
        Ok(output(item, observed, status))
    }

    #[tool(
        description = "Convert a current locally collected item valuation to a collected league currency; unavailable rates never produce a converted amount."
    )]
    async fn convert_item_price(
        &self,
        Parameters(input): Parameters<ConvertPriceInput>,
        context: RequestContext<rmcp::RoleServer>,
    ) -> Result<Json<ToolOutput>, McpError> {
        self.require(&context, "market.read").await?;
        validate_identifier(&input.target_currency_id, "targetCurrencyId")?;
        let item = self
            .current_valuation(
                &input.item_id,
                &input.league_id,
                &input.category_id,
                Some(&input.target_currency_id),
            )
            .await?;
        let observed = Some(item.item_observed_at);
        let status = item
            .conversion
            .as_ref()
            .map(|value| value.quality_status.as_str().to_owned())
            .unwrap_or_else(|| "unavailable".into());
        Ok(output(item, observed, status))
    }

    #[tool(
        description = "List collected exchange rates and currency valuations for a league, including source timestamps and validity."
    )]
    async fn get_currency_rates(
        &self,
        Parameters(input): Parameters<LeagueInput>,
        context: RequestContext<rmcp::RoleServer>,
    ) -> Result<Json<ToolOutput>, McpError> {
        self.require(&context, "market.read").await?;
        validate_identifier(&input.league_id, "leagueId")?;
        let rates = self
            .database
            .current_currency_rate_records(&input.league_id)
            .await
            .map_err(database_error)?;
        let observed = rates.iter().map(|row| row.observed_at).max();
        let status = freshness_status(observed);
        Ok(output(rates, observed, status))
    }

    #[tool(
        description = "Return historical collected item valuations with optional time bounds and pagination."
    )]
    async fn get_price_history(
        &self,
        Parameters(input): Parameters<PriceHistoryInput>,
        context: RequestContext<rmcp::RoleServer>,
    ) -> Result<Json<ToolOutput>, McpError> {
        self.require(&context, "market.history.read").await?;
        validate_identifier(&input.item_id, "itemId")?;
        validate_identifier(&input.league_id, "leagueId")?;
        validate_range(input.from, input.to)?;
        let rows = self
            .database
            .price_history_records(
                &input.item_id,
                &input.league_id,
                input.category_id.as_deref(),
                input.from,
                input.to,
                input.limit.unwrap_or(500).clamp(1, 1000),
                input.offset.unwrap_or(0),
            )
            .await
            .map_err(database_error)?;
        let observed = rows.iter().map(|row| row.source_observed_at).max();
        Ok(output(
            rows,
            observed,
            if observed.is_some() {
                "available"
            } else {
                "unavailableSourceData"
            },
        ))
    }

    #[tool(
        description = "Return historical collected exchange rates for a selected currency with optional time bounds and pagination."
    )]
    async fn get_currency_history(
        &self,
        Parameters(input): Parameters<CurrencyInput>,
        context: RequestContext<rmcp::RoleServer>,
    ) -> Result<Json<ToolOutput>, McpError> {
        self.require(&context, "market.history.read").await?;
        validate_identifier(&input.currency_id, "currencyId")?;
        validate_identifier(&input.league_id, "leagueId")?;
        validate_range(input.from, input.to)?;
        let rows = self
            .database
            .currency_history_records(
                &input.currency_id,
                &input.league_id,
                input.category_id.as_deref(),
                input.from,
                input.to,
                input.limit.unwrap_or(500).clamp(1, 1000),
                input.offset.unwrap_or(0),
            )
            .await
            .map_err(database_error)?;
        let observed = rows.iter().map(|row| row.source_observed_at).max();
        Ok(output(
            rows,
            observed,
            if observed.is_some() {
                "available"
            } else {
                "unavailableSourceData"
            },
        ))
    }

    #[tool(
        description = "Return calculated market movements, rolling averages, and price history using THOTH's Rust analytics engine."
    )]
    async fn get_market_trends(
        &self,
        Parameters(input): Parameters<TrendsInput>,
        context: RequestContext<rmcp::RoleServer>,
    ) -> Result<Json<ToolOutput>, McpError> {
        self.require(&context, "market.analytics.read").await?;
        validate_identifier(&input.item_id, "itemId")?;
        validate_identifier(&input.league_id, "leagueId")?;
        validate_identifier(&input.category_id, "categoryId")?;
        let data = self
            .analytics
            .item_analytics(
                &input.item_id,
                &input.league_id,
                &input.category_id,
                input.chart_days.unwrap_or(30),
                input.average_days.unwrap_or(7),
            )
            .await
            .map_err(database_error)?;
        let observed = data.data_quality.latest_observation_at;
        Ok(output(data, observed, "calculated"))
    }

    #[tool(
        description = "Return the existing Rust volatility calculation and data observation quality for an item."
    )]
    async fn get_item_volatility(
        &self,
        Parameters(input): Parameters<TrendsInput>,
        context: RequestContext<rmcp::RoleServer>,
    ) -> Result<Json<ToolOutput>, McpError> {
        self.require(&context, "market.analytics.read").await?;
        validate_identifier(&input.item_id, "itemId")?;
        validate_identifier(&input.league_id, "leagueId")?;
        validate_identifier(&input.category_id, "categoryId")?;
        let data = self
            .analytics
            .item_analytics(
                &input.item_id,
                &input.league_id,
                &input.category_id,
                input.chart_days.unwrap_or(30),
                input.average_days.unwrap_or(7),
            )
            .await
            .map_err(database_error)?;
        let observed = data.data_quality.latest_observation_at;
        Ok(output(
            json!({"itemId": data.item_id, "volatility": data.volatility, "dataQuality": data.data_quality}),
            observed,
            "calculated",
        ))
    }

    #[tool(
        description = "Return dynamically discovered currencies and their collected exchange rates for the league."
    )]
    async fn discover_currencies(
        &self,
        Parameters(input): Parameters<LeagueInput>,
        context: RequestContext<rmcp::RoleServer>,
    ) -> Result<Json<ToolOutput>, McpError> {
        self.require(&context, "market.read").await?;
        validate_identifier(&input.league_id, "leagueId")?;
        let currencies: Vec<CurrencyOption> = self
            .conversion
            .discover_currencies(&input.league_id)
            .await
            .map_err(database_error)?;
        let observed = currencies.iter().map(|currency| currency.observed_at).max();
        Ok(output(currencies, observed, freshness_status(observed)))
    }

    #[tool(
        description = "Convert historical item valuations using exchange snapshots from the same collection job or the nearest preceding compatible observation within 24 hours."
    )]
    async fn convert_historical_item_price(
        &self,
        Parameters(input): Parameters<HistoricalConversionInput>,
        context: RequestContext<rmcp::RoleServer>,
    ) -> Result<Json<ToolOutput>, McpError> {
        self.require(&context, "market.history.read").await?;
        validate_identifier(&input.item_id, "itemId")?;
        validate_identifier(&input.league_id, "leagueId")?;
        validate_identifier(&input.category_id, "categoryId")?;
        validate_identifier(&input.target_currency_id, "targetCurrencyId")?;
        validate_range(input.from, input.to)?;
        let rows = self
            .conversion
            .historical_valuations(
                &input.item_id,
                &input.league_id,
                &input.category_id,
                &input.target_currency_id,
                input.from,
                input.to,
                input.limit.unwrap_or(250).clamp(1, 1000),
                input.offset.unwrap_or(0),
            )
            .await
            .map_err(database_error)?;
        let observed = rows.iter().map(|row| row.item_observed_at).max();
        Ok(output(
            rows,
            observed,
            if observed.is_some() {
                "historical"
            } else {
                "unavailableSourceData"
            },
        ))
    }

    #[tool(
        description = "Return the available local data source, supported market categories, health, and freshness."
    )]
    async fn get_data_sources(
        &self,
        context: RequestContext<rmcp::RoleServer>,
    ) -> Result<Json<ToolOutput>, McpError> {
        self.require(&context, "sources.read").await?;
        let health = self
            .database
            .source_health()
            .await
            .map_err(database_error)?;
        let categories = self
            .database
            .market_categories(false)
            .await
            .map_err(database_error)?;
        let observed = health
            .last_successful_collection
            .as_deref()
            .and_then(parse_timestamp);
        Ok(output(
            json!({"sourceId": health.source_id, "name": health.name, "enabled": health.enabled, "healthStatus": health.health_status, "lastSuccessfulCollection": health.last_successful_collection, "categories": categories}),
            observed,
            freshness_status(observed),
        ))
    }

    #[tool(
        description = "Return recent local collection job status and safe event summaries without internal diagnostics or filesystem details."
    )]
    async fn get_collection_status(
        &self,
        context: RequestContext<rmcp::RoleServer>,
    ) -> Result<Json<ToolOutput>, McpError> {
        self.require(&context, "collection.status.read").await?;
        let status = self
            .database
            .collection_status()
            .await
            .map_err(database_error)?;
        let observed = status
            .source
            .last_successful_collection
            .as_deref()
            .and_then(parse_timestamp);
        Ok(output(
            safe_collection_status(status),
            observed,
            freshness_status(observed),
        ))
    }

    #[tool(
        description = "Request a supported poe.ninja market refresh using THOTH's existing collection service. Requires market.refresh permission and obeys the desktop network access policy."
    )]
    async fn request_market_refresh(
        &self,
        Parameters(input): Parameters<MarketRefreshInput>,
        context: RequestContext<rmcp::RoleServer>,
    ) -> Result<Json<ToolOutput>, McpError> {
        let identity = self.require(&context, "market.refresh").await?;
        validate_identifier(&input.league_id, "leagueId")?;
        let leagues = self.database.leagues(true).await.map_err(database_error)?;
        if !leagues.iter().any(|league| league.id == input.league_id) {
            return Err(invalid(
                "leagueId must identify a currently supported league",
            ));
        }
        let category_ids = input.category_ids.unwrap_or_default();
        if category_ids.len() > 12 {
            return Err(invalid("at most 12 category IDs may be requested"));
        }
        let categories = self
            .database
            .market_categories(true)
            .await
            .map_err(database_error)?;
        let mut unique = std::collections::HashSet::new();
        if category_ids
            .iter()
            .any(|id| !unique.insert(id) || !categories.iter().any(|category| &category.id == id))
        {
            return Err(invalid(
                "category IDs must be unique supported and enabled market categories",
            ));
        }
        let decision = self
            .permissions
            .request_refresh(
                &identity,
                &input.league_id,
                &category_ids,
                input.approval_id.as_deref(),
            )
            .await
            .map_err(database_error)?;
        match decision {
            permissions::RefreshDecision::Denied(message) => {
                Err(McpError::invalid_request(message, None))
            }
            permissions::RefreshDecision::Pending(approval) => Ok(output(
                json!({"status":"pending_approval","approval":approval}),
                None,
                "approvalRequired",
            )),
            permissions::RefreshDecision::Allowed => {
                let Some(collector) = &self.collector else {
                    return Err(McpError::internal_error(
                        "market collection service is unavailable",
                        None,
                    ));
                };
                let started = std::time::Instant::now();
                let run_id = collector
                    .start_manual(CollectionRequest {
                        league_id: Some(input.league_id.clone()),
                        category_id: None,
                        category_ids: (!category_ids.is_empty()).then_some(category_ids.clone()),
                        security_context: Some(crate::collection::SecurityCollectionContext {
                            client_id: identity.client_id.clone(),
                            transport: identity.transport.clone(),
                            approval_id: input.approval_id.clone(),
                        }),
                    })
                    .await
                    .map_err(database_error)?;
                self.permissions
                    .complete_refresh(
                        &identity,
                        &input.league_id,
                        &category_ids,
                        started.elapsed().as_millis().min(i64::MAX as u128) as i64,
                        true,
                    )
                    .await
                    .map_err(database_error)?;
                Ok(output(
                    json!({"status":"started","runId":run_id,"sourceId":"poe_ninja","leagueId":input.league_id,"categoryIds":category_ids}),
                    None,
                    "requestAccepted",
                ))
            }
        }
    }

    async fn current_valuation(
        &self,
        item_id: &str,
        league_id: &str,
        category_id: &str,
        target: Option<&str>,
    ) -> Result<crate::conversion::ItemValuation, McpError> {
        validate_identifier(item_id, "itemId")?;
        validate_identifier(league_id, "leagueId")?;
        validate_identifier(category_id, "categoryId")?;
        if let Some(target) = target {
            validate_identifier(target, "displayCurrencyId")?;
        }
        self.conversion
            .current_valuation(item_id, league_id, category_id, target)
            .await
            .map_err(database_error)?
            .ok_or_else(|| invalid("the item was not found in local market data"))
    }

    #[tool(description = "List local watchlists and summary counts. Requires watchlist.read.")]
    async fn list_watchlists(
        &self,
        context: RequestContext<rmcp::RoleServer>,
    ) -> Result<Json<ToolOutput>, McpError> {
        self.require(&context, "watchlist.read").await?;
        let data = crate::watchlists::WatchlistService::new(self.database.clone())
            .list(true)
            .await
            .map_err(database_error)?;
        Ok(output(data, None, "available"))
    }

    #[tool(
        description = "Read a watchlist and its current entry valuations. Requires watchlist.read."
    )]
    async fn get_watchlist(
        &self,
        Parameters(input): Parameters<WatchlistGetInput>,
        context: RequestContext<rmcp::RoleServer>,
    ) -> Result<Json<ToolOutput>, McpError> {
        self.require(&context, "watchlist.read").await?;
        validate_identifier(&input.watchlist_id, "watchlistId")?;
        let service = crate::watchlists::WatchlistService::new(self.database.clone());
        let data = service
            .entries(
                &input.watchlist_id,
                input.league_id.as_deref(),
                input.currency_id.as_deref(),
                false,
            )
            .await
            .map_err(database_error)?;
        let summary = service
            .list(true)
            .await
            .map_err(database_error)?
            .into_iter()
            .find(|row| row.watchlist_id == input.watchlist_id)
            .ok_or_else(|| invalid("watchlistId was not found"))?;
        Ok(output(
            json!({"watchlist":summary,"entries":data}),
            None,
            "available",
        ))
    }

    #[tool(
        description = "Create, rename, archive, restore or delete a watchlist. Requires watchlist.write. Delete is soft and preserves historical data."
    )]
    async fn manage_watchlist(
        &self,
        Parameters(input): Parameters<WatchlistManageInput>,
        context: RequestContext<rmcp::RoleServer>,
    ) -> Result<Json<ToolOutput>, McpError> {
        let identity = self.require(&context, "watchlist.write").await?;
        let service = crate::watchlists::WatchlistService::new(self.database.clone());
        let result = match input.operation.as_str() {
            "create" => service
                .create(
                    input.name.as_deref().unwrap_or(""),
                    input.description.as_deref(),
                    input.currency_id.as_deref(),
                    input.notes.as_deref(),
                    Some(&identity.client_id),
                    &identity.transport,
                )
                .await
                .map(|id| json!({"watchlistId":id})),
            "rename" | "update" | "archive" | "restore" | "delete" => {
                let id = input
                    .watchlist_id
                    .as_deref()
                    .ok_or_else(|| invalid("watchlistId is required"))?;
                service
                    .update(
                        id,
                        input.name.as_deref(),
                        input.description.as_deref(),
                        input.currency_id.as_deref(),
                        input.notes.as_deref(),
                        match input.operation.as_str() {
                            "archive" => Some(true),
                            "restore" => Some(false),
                            _ => None,
                        },
                        input.operation == "delete",
                        Some(&identity.client_id),
                        &identity.transport,
                    )
                    .await
                    .map(|_| json!({"watchlistId":id,"status":"updated"}))
            }
            _ => {
                return Err(invalid(
                    "operation must be create, rename, update, archive, restore or delete",
                ))
            }
        }
        .map_err(database_error)?;
        Ok(output(result, None, "available"))
    }

    #[tool(
        description = "Add or remove an item in a watchlist using stable local IDs. Requires watchlist.write."
    )]
    async fn manage_watchlist_item(
        &self,
        Parameters(input): Parameters<WatchlistItemManageInput>,
        context: RequestContext<rmcp::RoleServer>,
    ) -> Result<Json<ToolOutput>, McpError> {
        let identity = self.require(&context, "watchlist.write").await?;
        let service = crate::watchlists::WatchlistService::new(self.database.clone());
        match input.operation.as_str() {
            "add" => {
                let id = service
                    .add_entry(
                        &input.watchlist_id,
                        &input
                            .item_id
                            .as_deref()
                            .ok_or_else(|| invalid("itemId required"))?,
                        &input
                            .league_id
                            .as_deref()
                            .ok_or_else(|| invalid("leagueId required"))?,
                        &input
                            .category_id
                            .as_deref()
                            .ok_or_else(|| invalid("categoryId required"))?,
                        input.notes.as_deref(),
                        input.target_price,
                        input.target_currency_id.as_deref(),
                        None,
                        Some(&identity.client_id),
                        &identity.transport,
                    )
                    .await
                    .map_err(database_error)?;
                Ok(output(json!({"entryId":id}), None, "available"))
            }
            "remove" => {
                let entry = input
                    .entry_id
                    .as_deref()
                    .ok_or_else(|| invalid("entryId required"))?;
                service
                    .edit_entry(
                        entry,
                        None,
                        None,
                        None,
                        None,
                        true,
                        Some(&identity.client_id),
                        &identity.transport,
                    )
                    .await
                    .map_err(database_error)?;
                Ok(output(
                    json!({"entryId":entry,"removed":true}),
                    None,
                    "available",
                ))
            }
            "move" | "copy" => {
                let entry = input
                    .entry_id
                    .as_deref()
                    .ok_or_else(|| invalid("entryId required"))?;
                let target = input
                    .target_watchlist_id
                    .as_deref()
                    .ok_or_else(|| invalid("targetWatchlistId required"))?;
                let id = service
                    .transfer_entry(
                        entry,
                        target,
                        input.operation == "copy",
                        Some(&identity.client_id),
                        &identity.transport,
                    )
                    .await
                    .map_err(database_error)?;
                Ok(output(
                    json!({"entryId":id,"operation":input.operation}),
                    None,
                    "available",
                ))
            }
            "update" => {
                let entry = input
                    .entry_id
                    .as_deref()
                    .ok_or_else(|| invalid("entryId required"))?;
                service
                    .edit_entry(
                        entry,
                        input.notes.as_deref(),
                        input.target_price.map(Some),
                        input.target_currency_id.as_deref().map(Some),
                        input.enabled,
                        false,
                        Some(&identity.client_id),
                        &identity.transport,
                    )
                    .await
                    .map_err(database_error)?;
                Ok(output(
                    json!({"entryId":entry,"updated":true}),
                    None,
                    "available",
                ))
            }
            _ => Err(invalid(
                "operation must be add, remove, update, move or copy",
            )),
        }
    }

    #[tool(
        description = "Return watchlist entry valuation coverage. Requires watchlist.analytics.read."
    )]
    async fn get_watchlist_analytics(
        &self,
        Parameters(input): Parameters<WatchlistGetInput>,
        context: RequestContext<rmcp::RoleServer>,
    ) -> Result<Json<ToolOutput>, McpError> {
        self.require(&context, "watchlist.analytics.read").await?;
        let service = crate::watchlists::WatchlistService::new(self.database.clone());
        let summary = service
            .current_analytics(
                &input.watchlist_id,
                input.league_id.as_deref(),
                input.currency_id.as_deref(),
            )
            .await
            .map_err(database_error)?;
        let history = if let (Some(from), Some(to), Some(league), Some(currency)) = (
            input.from,
            input.to,
            input.league_id.as_deref(),
            input.currency_id.as_deref(),
        ) {
            service
                .historical_analytics(
                    &input.watchlist_id,
                    league,
                    currency,
                    from,
                    to,
                    input
                        .membership_mode
                        .as_deref()
                        .unwrap_or("historicalMembership"),
                )
                .await
                .map_err(database_error)?
        } else {
            Vec::new()
        };
        Ok(output(
            json!({"summary":summary,"historicalPerformance":history,"membershipMode":input.membership_mode,"measurementPeriod":{"from":input.from,"to":input.to}}),
            None,
            "available",
        ))
    }

    #[tool(
        description = "List price alert events, including unacknowledged alerts. Requires watchlist.read."
    )]
    async fn get_price_alerts(
        &self,
        Parameters(input): Parameters<AlertsInput>,
        context: RequestContext<rmcp::RoleServer>,
    ) -> Result<Json<ToolOutput>, McpError> {
        self.require(&context, "watchlist.read").await?;
        let service = crate::watchlists::WatchlistService::new(self.database.clone());
        let rules = service
            .alert_rules(input.watchlist_id.as_deref())
            .await
            .map_err(database_error)?;
        let events = service
            .alert_events(
                input.watchlist_id.as_deref(),
                input.unacknowledged_only.unwrap_or(false),
                input.limit.unwrap_or(100),
            )
            .await
            .map_err(database_error)?;
        Ok(output(
            json!({"rules":rules,"events":events}),
            None,
            "available",
        ))
    }

    #[tool(description = "Acknowledge selected alert events. Requires watchlist.write.")]
    async fn acknowledge_price_alert(
        &self,
        Parameters(input): Parameters<AcknowledgeAlertsInput>,
        context: RequestContext<rmcp::RoleServer>,
    ) -> Result<Json<ToolOutput>, McpError> {
        let identity = self.require(&context, "watchlist.write").await?;
        if input.event_ids.is_empty() || input.event_ids.len() > 100 {
            return Err(invalid("provide between 1 and 100 event IDs"));
        }
        crate::watchlists::WatchlistService::new(self.database.clone())
            .acknowledge(
                &input.event_ids,
                Some(&identity.client_id),
                &identity.transport,
            )
            .await
            .map_err(database_error)?;
        Ok(output(
            json!({"acknowledged":input.event_ids.len()}),
            None,
            "available",
        ))
    }

    #[tool(
        description = "Create a price alert rule for a tracked entry. Requires watchlist.write."
    )]
    async fn manage_price_alert(
        &self,
        Parameters(input): Parameters<AlertRuleInput>,
        context: RequestContext<rmcp::RoleServer>,
    ) -> Result<Json<ToolOutput>, McpError> {
        let identity = self.require(&context, "watchlist.write").await?;
        let service = crate::watchlists::WatchlistService::new(self.database.clone());
        match input.operation.as_deref().unwrap_or("create") {
            "create" => {
                let id = service
                    .create_rule(
                        input.entry_id.as_deref().unwrap_or(""),
                        input.rule_type.as_deref().unwrap_or(""),
                        input.threshold_value.unwrap_or(f64::NAN),
                        input.currency_id.as_deref(),
                        input.comparison_window_days,
                        Some(&identity.client_id),
                        &identity.transport,
                    )
                    .await
                    .map_err(database_error)?;
                Ok(output(json!({"ruleId":id}), None, "available"))
            }
            "update" | "enable" | "disable" | "delete" => {
                let id = input
                    .rule_id
                    .as_deref()
                    .ok_or_else(|| invalid("ruleId is required"))?;
                service
                    .update_rule(
                        id,
                        if input.operation.as_deref() == Some("enable") {
                            Some(true)
                        } else if input.operation.as_deref() == Some("disable") {
                            Some(false)
                        } else {
                            input.enabled
                        },
                        input.operation.as_deref() == Some("delete"),
                        input.threshold_value,
                        input.currency_id.as_deref(),
                        input.comparison_window_days,
                        Some(&identity.client_id),
                        &identity.transport,
                    )
                    .await
                    .map_err(database_error)?;
                Ok(output(
                    json!({"ruleId":id,"status":"updated"}),
                    None,
                    "available",
                ))
            }
            _ => Err(invalid(
                "operation must be create, update, enable, disable or delete",
            )),
        }
    }

    #[tool(
        description = "Compare up to 10 locally collected items in a selected common currency. Requires market.analytics.read."
    )]
    async fn compare_market_items(
        &self,
        Parameters(input): Parameters<CompareItemsInput>,
        context: RequestContext<rmcp::RoleServer>,
    ) -> Result<Json<ToolOutput>, McpError> {
        self.require(&context, "market.analytics.read").await?;
        if input.items.is_empty() || input.items.len() > 10 {
            return Err(invalid("select between 1 and 10 items"));
        }
        let mut rows = Vec::new();
        for item in input.items {
            let valuation = self
                .current_valuation(
                    &item.item_id,
                    &item.league_id,
                    &item.category_id,
                    input.currency_id.as_deref(),
                )
                .await?;
            let analytics = self
                .analytics
                .item_analytics(&item.item_id, &item.league_id, &item.category_id, 30, 7)
                .await
                .map_err(database_error)?;
            rows.push(json!({"valuation":valuation,"analytics":analytics}));
        }
        Ok(output(rows, None, "available"))
    }

    #[tool(
        description = "Summarize collected category counts and current price coverage. Requires market.analytics.read."
    )]
    async fn get_category_analytics(
        &self,
        Parameters(input): Parameters<LeagueInput>,
        context: RequestContext<rmcp::RoleServer>,
    ) -> Result<Json<ToolOutput>, McpError> {
        self.require(&context, "market.analytics.read").await?;
        validate_identifier(&input.league_id, "leagueId")?;
        let categories=sqlx::query("SELECT category_id,display_name FROM market_categories WHERE collection_type='stash' ORDER BY display_name").fetch_all(&self.database.pool).await.map_err(|e|database_error(e.into()))?;
        let mut data = Vec::new();
        let now = now_seconds();
        for category in categories {
            let id: String = category
                .try_get("category_id")
                .map_err(|e| database_error(e.into()))?;
            let name: String = category
                .try_get("display_name")
                .map_err(|e| database_error(e.into()))?;
            let current=sqlx::query("SELECT item_id,primary_value,reference_currency,CAST(strftime('%s',observed_at) AS INTEGER) observed_at FROM current_market_prices WHERE league_id=? AND category_id=?").bind(&input.league_id).bind(&id).fetch_all(&self.database.pool).await.map_err(|e|database_error(e.into()))?;
            let history=sqlx::query("SELECT item_id,primary_value,reference_currency,source_observed_at FROM market_price_snapshots WHERE league_id=? AND category_id=? ORDER BY source_observed_at DESC LIMIT 20000").bind(&input.league_id).bind(&id).fetch_all(&self.database.pool).await.map_err(|e|database_error(e.into()))?;
            let mut by_item =
                std::collections::HashMap::<String, Vec<(i64, f64, Option<String>)>>::new();
            for row in history {
                let item: String = row
                    .try_get("item_id")
                    .map_err(|e| database_error(e.into()))?;
                let at: i64 = row
                    .try_get("source_observed_at")
                    .map_err(|e| database_error(e.into()))?;
                let value: f64 = row
                    .try_get("primary_value")
                    .map_err(|e| database_error(e.into()))?;
                let currency: Option<String> = row
                    .try_get("reference_currency")
                    .map_err(|e| database_error(e.into()))?;
                by_item.entry(item).or_default().push((at, value, currency));
            }
            let mut refs = std::collections::HashSet::new();
            let mut valid_values = Vec::new();
            let mut movements = Vec::<(String, String, f64, i64)>::new();
            let mut latest = None;
            let mut valid_count = 0usize;
            for row in &current {
                let item: String = row
                    .try_get("item_id")
                    .map_err(|e| database_error(e.into()))?;
                let value: f64 = row
                    .try_get("primary_value")
                    .map_err(|e| database_error(e.into()))?;
                let currency: Option<String> = row
                    .try_get("reference_currency")
                    .map_err(|e| database_error(e.into()))?;
                let at: i64 = row
                    .try_get("observed_at")
                    .map_err(|e| database_error(e.into()))?;
                latest = Some(latest.map_or(at, |old: i64| old.max(at)));
                if value.is_finite() && value >= 0.0 {
                    valid_count += 1;
                    if let Some(c) = currency.as_ref() {
                        refs.insert(c.clone());
                    }
                    valid_values.push((value, currency.clone()));
                }
                if let Some(records) = by_item.get_mut(&item) {
                    records.sort_by_key(|x| x.0);
                    if records.len() >= 2 {
                        let newest = records.last().unwrap();
                        if newest.1.is_finite() && newest.1 >= 0.0 {
                            let cutoff = newest.0 - 7 * 86400;
                            let baseline = records.iter().rev().find(|(t, v, c)| {
                                *t <= cutoff
                                    && *t >= cutoff - 86400
                                    && v.is_finite()
                                    && *v > 0.0
                                    && *c == currency
                            });
                            if let Some((_, base, _)) = baseline {
                                let movement = (newest.1 - base) / base * 100.0;
                                if movement.is_finite() {
                                    movements.push((
                                        item.clone(),
                                        name.clone(),
                                        movement,
                                        records.len() as i64,
                                    ));
                                }
                            }
                        }
                    }
                }
            }
            let item_count = current.len();
            let history_count = by_item.values().filter(|rows| !rows.is_empty()).count();
            let denomination = if refs.len() == 1
                && valid_values
                    .iter()
                    .all(|(_, currency)| currency.as_ref() == refs.iter().next())
            {
                refs.iter().next().cloned()
            } else {
                None
            };
            valid_values.sort_by(|a, b| a.0.total_cmp(&b.0));
            let median = if denomination.is_some() && valid_values.len() > 0 {
                let n = valid_values.len();
                Some(if n % 2 == 1 {
                    valid_values[n / 2].0
                } else {
                    (valid_values[n / 2 - 1].0 + valid_values[n / 2].0) / 2.0
                })
            } else {
                None
            };
            let avg = if movements.len() >= 2 {
                Some(movements.iter().map(|x| x.2).sum::<f64>() / movements.len() as f64)
            } else {
                None
            };
            movements.sort_by(|a, b| a.2.total_cmp(&b.2));
            let lowest = if movements.len() >= 2 {
                movements.iter().filter(|x|x.2<0.0).min_by(|a,b|a.2.total_cmp(&b.2)).map(|x|json!({"itemId":x.0,"itemName":x.1,"percentageChange":x.2,"observationCount":x.3}))
            } else {
                None
            };
            let highest = if movements.len() >= 2 {
                movements.iter().filter(|x|x.2>0.0).max_by(|a,b|a.2.total_cmp(&b.2)).map(|x|json!({"itemId":x.0,"itemName":x.1,"percentageChange":x.2,"observationCount":x.3}))
            } else {
                None
            };
            let freshness = latest
                .map(|at| if now - at <= 86400 { "fresh" } else { "stale" })
                .unwrap_or("unavailable");
            data.push(json!({"categoryId":id,"name":name,"collectedItems":item_count,"itemsWithHistory":history_count,"validValuations":valid_count,"denomination":denomination,"medianValuation":median,"averagePercentageMovement":avg,"highestPositiveMover":highest,"highestNegativeMover":lowest,"movementRankingCount":movements.len(),"latestObservationAt":latest,"freshness":freshness,"historySnapshotLimit":20000}));
        }
        Ok(output(data, None, "available"))
    }
}

#[tool_handler(router = self.tool_router)]
impl ServerHandler for McpServer {
    fn get_info(&self) -> ServerConfig {
        ServerConfig::new(
            ServerCapabilities::builder()
                .enable_tools()
                .enable_resources()
                .build(),
        )
        .with_server_info(Implementation::new("thoth-mcp", env!("CARGO_PKG_VERSION")))
        .with_instructions("Access locally collected THOTH market data and manage local watchlists and alerts through permission-checked, audited tools. Currency conversions use collected exchange observations.")
    }

    async fn list_resources(
        &self,
        _request: Option<PaginatedRequestParams>,
        context: RequestContext<rmcp::RoleServer>,
    ) -> Result<ListResourcesResult, McpError> {
        self.require(&context, "market.read").await?;
        let resources = [
            ("thoth://leagues", "leagues", "Locally known leagues"),
            (
                "thoth://market/overview",
                "market-overview",
                "Market collection overview",
            ),
            (
                "thoth://market/categories",
                "market-categories",
                "Supported market categories",
            ),
            ("thoth://sources", "sources", "Local source health"),
            (
                "thoth://collection/status",
                "collection-status",
                "Recent collection status",
            ),
            (
                "thoth://configuration/summary",
                "configuration-summary",
                "Safe configuration summary without paths or secrets",
            ),
        ]
        .into_iter()
        .map(|(uri, name, description)| {
            Resource::new(uri, name)
                .with_description(description)
                .with_mime_type("application/json")
        })
        .collect();
        Ok(ListResourcesResult::with_all_items(resources))
    }

    async fn read_resource(
        &self,
        request: ReadResourceRequestParams,
        context: RequestContext<rmcp::RoleServer>,
    ) -> Result<ReadResourceResponse, McpError> {
        let permission = match request.uri.as_str() {
            "thoth://sources" => "sources.read",
            "thoth://collection/status" => "collection.status.read",
            _ => "market.read",
        };
        self.require(&context, permission).await?;
        let (data, observation_timestamp) = match request.uri.as_str() {
            "thoth://leagues" => (
                serde_json::to_value(self.database.leagues(false).await.map_err(database_error)?),
                None,
            ),
            "thoth://market/categories" => (
                serde_json::to_value(
                    self.database
                        .market_categories(false)
                        .await
                        .map_err(database_error)?,
                ),
                None,
            ),
            "thoth://sources" => {
                let health = self
                    .database
                    .source_health()
                    .await
                    .map_err(database_error)?;
                let categories = self
                    .database
                    .market_categories(false)
                    .await
                    .map_err(database_error)?;
                let observation = self
                    .database
                    .latest_market_observation_timestamp(None)
                    .await
                    .map_err(database_error)?;
                (
                    Ok(
                        json!({"sourceId": health.source_id, "name": health.name, "enabled": health.enabled, "healthStatus": health.health_status, "categories": categories}),
                    ),
                    observation,
                )
            }
            "thoth://collection/status" => (
                serde_json::to_value(safe_collection_status(
                    self.database
                        .collection_status()
                        .await
                        .map_err(database_error)?,
                )),
                self.database
                    .latest_market_observation_timestamp(None)
                    .await
                    .map_err(database_error)?,
            ),
            "thoth://market/overview" => {
                let leagues = self.database.leagues(true).await.map_err(database_error)?;
                let mut summaries = Vec::new();
                let mut latest_observation = None;
                for league in leagues {
                    let (items, rates) = self
                        .database
                        .market_summary_counts(&league.id)
                        .await
                        .map_err(database_error)?;
                    let health = self
                        .database
                        .source_health()
                        .await
                        .map_err(database_error)?;
                    let league_observation = self
                        .database
                        .latest_market_observation_timestamp(Some(&league.id))
                        .await
                        .map_err(database_error)?;
                    if let Some(observed) = league_observation {
                        latest_observation = Some(
                            latest_observation
                                .map_or(observed, |current: i64| current.max(observed)),
                        );
                    }
                    summaries.push(json!({"league": league, "collectedItemCount": items, "availableCurrencyRateCount": rates, "lastSuccessfulCollection": health.last_successful_collection, "latestMarketObservation": league_observation}));
                }
                (
                    Ok(json!({"sourceId": "poe_ninja", "leagues": summaries})),
                    latest_observation,
                )
            }
            "thoth://configuration/summary" => {
                let categories = self
                    .database
                    .market_categories(false)
                    .await
                    .map_err(database_error)?;
                (
                    Ok(
                        json!({"application": "THOTH", "version": env!("CARGO_PKG_VERSION"), "database": "local SQLite", "mcpMode": "read-only", "supportedCategoryCount": categories.len()}),
                    ),
                    None,
                )
            }
            _ => return Err(McpError::resource_not_found(request.uri, None)),
        };
        let data = data.map_err(|_| {
            McpError::internal_error("Unable to serialize local resource data", None)
        })?;
        let health = self
            .database
            .source_health()
            .await
            .map_err(database_error)?;
        let resource = resource_metadata(
            health.source_id,
            data,
            now_seconds(),
            observation_timestamp,
            health.last_successful_collection,
        );
        let contents = serde_json::to_string(&resource).map_err(|_| {
            McpError::internal_error("Unable to serialize local resource data", None)
        })?;
        Ok(ReadResourceResult::new(vec![ResourceContents::text(contents, request.uri)]).into())
    }
}

pub async fn serve(
    database: Database,
    collector: Arc<CollectionService>,
    mode: McpMode,
) -> Result<(), Box<dyn std::error::Error>> {
    match mode {
        McpMode::Stdio => serve_stdio(database, collector).await,
        McpMode::Http { port } => serve_http(database, collector, port).await,
    }
}

async fn serve_stdio(
    database: Database,
    collector: Arc<CollectionService>,
) -> Result<(), Box<dyn std::error::Error>> {
    use rmcp::service::ServiceExt;
    let running = McpServer::new(database, Some(collector), true)
        .serve(rmcp::transport::stdio())
        .await?;
    let cancellation = running.cancellation_token();
    let task = tokio::spawn(running.waiting());
    tokio::select! {
        result = task => { result??; }
        signal = tokio::signal::ctrl_c() => {
            signal?;
            cancellation.cancel();
        }
    }
    Ok(())
}

async fn serve_http(
    database: Database,
    collector: Arc<CollectionService>,
    port: u16,
) -> Result<(), Box<dyn std::error::Error>> {
    let cancellation = CancellationToken::new();
    let config = StreamableHttpServerConfig::default()
        .with_json_response(true)
        .with_legacy_session_mode(false)
        .with_sse_keep_alive(None)
        .with_allowed_origins([
            "http://127.0.0.1:*",
            "http://localhost:*",
            "tauri://localhost",
            "http://tauri.localhost",
        ])
        .enforce_origin_validation()
        .with_cancellation_token(cancellation.clone());
    let auth_database = database.clone();
    let service: StreamableHttpService<McpServer, LocalSessionManager> = StreamableHttpService::new(
        move || {
            Ok(McpServer::new(
                database.clone(),
                Some(collector.clone()),
                false,
            ))
        },
        Arc::new(LocalSessionManager::default()),
        config,
    );
    let router = axum::Router::new()
        .route_service("/mcp", service)
        .route_layer(axum::middleware::from_fn_with_state(
            PermissionService::new(auth_database),
            permissions::http_auth,
        ));
    let listener = tokio::net::TcpListener::bind(("127.0.0.1", port)).await?;
    let address = listener.local_addr()?;
    tracing::info!(address = %address, path = "/mcp", "THOTH MCP Streamable HTTP listening on loopback");
    axum::serve(listener, router)
        .with_graceful_shutdown(async move {
            let _ = tokio::signal::ctrl_c().await;
            cancellation.cancel();
        })
        .await?;
    Ok(())
}

fn output(
    data: impl Serialize,
    observed_at: Option<i64>,
    quality_status: impl Into<String>,
) -> Json<ToolOutput> {
    let data = serde_json::to_value(data).unwrap_or(Value::Null);
    Json(ToolOutput {
        source_id: "poe_ninja".into(),
        observation_timestamp: observed_at,
        quality_status: quality_status.into(),
        data,
    })
}

fn resource_metadata(
    source_id: String,
    data: Value,
    retrieved_at: i64,
    observation_timestamp: Option<i64>,
    last_successful_collection: Option<String>,
) -> Value {
    let quality_status = observation_timestamp
        .map(|observed_at| freshness_status(Some(observed_at)))
        .unwrap_or("unavailableSourceData");
    json!({
        "sourceId": source_id,
        "retrievedAt": retrieved_at,
        "observationTimestamp": observation_timestamp,
        "lastSuccessfulCollection": last_successful_collection,
        "qualityStatus": quality_status,
        "data": data,
    })
}

fn database_error(error: crate::error::AppError) -> McpError {
    tracing::error!(error = %error, "MCP data request failed");
    McpError::internal_error("Local THOTH data request failed", None)
}

fn invalid(message: &str) -> McpError {
    McpError::invalid_params(message.to_owned(), None)
}

fn validate_identifier(value: &str, label: &str) -> Result<(), McpError> {
    if value.trim().is_empty() || value.len() > 200 || value.contains('\0') {
        return Err(invalid(&format!(
            "{label} must contain 1 to 200 valid characters"
        )));
    }
    Ok(())
}

fn validate_range(from: Option<i64>, to: Option<i64>) -> Result<(), McpError> {
    if from.is_some_and(|value| value < 0) || to.is_some_and(|value| value < 0) {
        return Err(invalid("time bounds must be non-negative Unix timestamps"));
    }
    if from.zip(to).is_some_and(|(start, end)| start > end) {
        return Err(invalid("from must be less than or equal to to"));
    }
    Ok(())
}

fn parse_timestamp(value: &str) -> Option<i64> {
    value.parse::<i64>().ok().or_else(|| {
        let parsed =
            time::OffsetDateTime::parse(value, &time::format_description::well_known::Rfc3339)
                .ok()?;
        Some(parsed.unix_timestamp())
    })
}

fn freshness_status(observed_at: Option<i64>) -> &'static str {
    match observed_at {
        None => "unavailableSourceData",
        Some(value) if now_seconds().saturating_sub(value) > 24 * 60 * 60 => "stale",
        Some(_) => "available",
    }
}

fn safe_collection_status(status: CollectionStatus) -> Value {
    let safe_jobs = status
        .jobs
        .into_iter()
        .map(|job| {
            json!({
                "jobId": job.job_id,
                "sourceId": job.source_id,
                "leagueId": job.league_id,
                "startedAt": job.started_at,
                "completedAt": job.completed_at,
                "status": job.status,
                "recordsRetrieved": job.records_retrieved,
                "recordsStored": job.records_stored,
                "hasFailure": job.failure_information.is_some(),
            })
        })
        .collect::<Vec<_>>();
    let safe_logs = status
        .recent_logs
        .into_iter()
        .map(|log| {
            json!({
                "logId": log.log_id,
                "loggedAt": log.logged_at,
                "jobId": log.job_id,
                "leagueId": log.league_id,
                "categoryId": log.category_id,
                "eventType": log.event_type,
                "status": log.status,
            })
        })
        .collect::<Vec<_>>();
    json!({
        "source": {"sourceId": status.source.source_id, "name": status.source.name, "enabled": status.source.enabled, "healthStatus": status.source.health_status, "lastSuccessfulCollection": status.source.last_successful_collection, "lastAttemptedCollection": status.source.last_attempted_collection},
        "jobs": safe_jobs,
        "recentLogs": safe_logs,
    })
}

#[cfg(test)]
mod resource_timestamp_tests {
    use super::resource_metadata;
    use serde_json::json;

    #[test]
    fn recent_retrieval_does_not_make_old_market_observations_fresh() {
        let retrieved_at = super::now_seconds();
        let old_observation = retrieved_at - 86_401;
        let resource = resource_metadata(
            "poe_ninja".into(),
            json!({"leagues":[{"collectedItemCount":12}]}),
            retrieved_at,
            Some(old_observation),
            Some("2033-05-17T00:00:00Z".into()),
        );

        assert_eq!(resource["retrievedAt"], retrieved_at);
        assert_eq!(resource["observationTimestamp"], old_observation);
        assert_eq!(resource["qualityStatus"], "stale");
        assert_eq!(resource["lastSuccessfulCollection"], "2033-05-17T00:00:00Z");
    }

    #[test]
    fn empty_market_dataset_is_unavailable_even_when_retrieved_just_now() {
        let retrieved_at = super::now_seconds();
        let resource = resource_metadata(
            "poe_ninja".into(),
            json!({"leagues":[]}),
            retrieved_at,
            None,
            Some("2033-05-18T03:33:20Z".into()),
        );

        assert_eq!(resource["qualityStatus"], "unavailableSourceData");
        assert!(resource["observationTimestamp"].is_null());
    }

    #[test]
    fn configuration_resource_does_not_claim_market_freshness() {
        let retrieved_at = super::now_seconds();
        let resource = resource_metadata(
            "poe_ninja".into(),
            json!({"application":"THOTH","supportedCategoryCount":24}),
            retrieved_at,
            None,
            Some("2033-05-18T03:33:20Z".into()),
        );

        assert_eq!(resource["retrievedAt"], retrieved_at);
        assert_eq!(resource["qualityStatus"], "unavailableSourceData");
        assert!(resource["observationTimestamp"].is_null());
    }
}

fn now_seconds() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs() as i64
}
