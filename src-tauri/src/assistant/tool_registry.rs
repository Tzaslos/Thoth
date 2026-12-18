use serde_json::{json, Value};

pub(super) fn definitions() -> Vec<Value> {
    let specs = [
        ("get_leagues", "List locally known Path of Exile 2 leagues.", json!({"type":"object","properties":{},"additionalProperties":false})),
        ("get_market_overview", "Summarize locally collected market coverage and source freshness for a league.", json!({"type":"object","properties":{"leagueId":{"type":"string"}},"required":["leagueId"],"additionalProperties":false})),
        ("search_market_items", "Search locally collected items by name in a league and category.", json!({"type":"object","properties":{"leagueId":{"type":"string"},"categoryId":{"type":"string"},"query":{"type":"string"},"limit":{"type":"integer","minimum":1,"maximum":250}},"required":["leagueId","categoryId","query"],"additionalProperties":false})),
        ("find_tracked_items", "Search the user's active watchlists across all saved leagues for a tracked item. Returns the exact saved itemId, leagueId and categoryId; use these returned IDs for follow-up market or attribute lookups and never substitute the current league.", json!({"type":"object","properties":{"query":{"type":"string"},"limit":{"type":"integer","minimum":1,"maximum":100}},"required":["query"],"additionalProperties":false})),
        ("get_item_attributes", "Retrieve source-provided attributes, modifier groups, properties, requirements, variant and corruption for a locally collected item. Values are source-level metadata, not guaranteed rolls on a specific trade listing; missing fields are not inferred.", json!({"type":"object","properties":{"itemId":{"type":"string"},"leagueId":{"type":"string"},"categoryId":{"type":"string"}},"required":["itemId","leagueId","categoryId"],"additionalProperties":false})),
        ("get_item_price", "Get the source valuation, reference currency, listings, and timestamp for a market item.", json!({"type":"object","properties":{"itemId":{"type":"string"},"leagueId":{"type":"string"},"categoryId":{"type":"string"}},"required":["itemId","leagueId","categoryId"],"additionalProperties":false})),
        ("get_item_valuation", "Get an item valuation and optionally convert it to a collected game currency.", json!({"type":"object","properties":{"itemId":{"type":"string"},"leagueId":{"type":"string"},"categoryId":{"type":"string"},"displayCurrencyId":{"type":"string"}},"required":["itemId","leagueId","categoryId"],"additionalProperties":false})),
        ("convert_item_price", "Convert an item valuation using a currently collected exchange observation.", json!({"type":"object","properties":{"itemId":{"type":"string"},"leagueId":{"type":"string"},"categoryId":{"type":"string"},"targetCurrencyId":{"type":"string"}},"required":["itemId","leagueId","categoryId","targetCurrencyId"],"additionalProperties":false})),
        ("get_currency_rates", "List collected current exchange-rate observations for a league.", json!({"type":"object","properties":{"leagueId":{"type":"string"},"categoryId":{"type":"string"},"search":{"type":"string"},"limit":{"type":"integer","minimum":1,"maximum":250}},"required":["leagueId"],"additionalProperties":false})),
        ("discover_currencies", "Discover currencies from locally collected exchange data for a league.", json!({"type":"object","properties":{"leagueId":{"type":"string"}},"required":["leagueId"],"additionalProperties":false})),
        ("get_price_history", "Retrieve bounded historical item-price observations.", json!({"type":"object","properties":{"itemId":{"type":"string"},"leagueId":{"type":"string"},"categoryId":{"type":"string"},"from":{"type":"integer"},"to":{"type":"integer"},"limit":{"type":"integer","minimum":1,"maximum":1000}},"required":["itemId","leagueId"],"additionalProperties":false})),
        ("get_currency_history", "Retrieve bounded historical exchange-rate observations.", json!({"type":"object","properties":{"currencyId":{"type":"string"},"leagueId":{"type":"string"},"categoryId":{"type":"string"},"from":{"type":"integer"},"to":{"type":"integer"},"limit":{"type":"integer","minimum":1,"maximum":1000}},"required":["currencyId","leagueId"],"additionalProperties":false})),
        ("get_market_trends", "Calculate observed item price movement and rolling averages with THOTH analytics.", trend_schema()),
        ("get_item_volatility", "Calculate observed item price volatility and data quality with THOTH analytics.", trend_schema()),
        ("convert_historical_item_price", "Convert historical item snapshots using matching historical exchange observations.", json!({"type":"object","properties":{"itemId":{"type":"string"},"leagueId":{"type":"string"},"categoryId":{"type":"string"},"currencyId":{"type":"string"},"from":{"type":"integer"},"to":{"type":"integer"},"limit":{"type":"integer","minimum":1,"maximum":500}},"required":["itemId","leagueId","categoryId","currencyId"],"additionalProperties":false})),
        ("get_data_sources", "Return safe local source health and supported categories.", json!({"type":"object","properties":{},"additionalProperties":false})),
        ("get_collection_status", "Return recent safe local collection status.", json!({"type":"object","properties":{},"additionalProperties":false})),
        ("get_dashboard_summary", "Summarize collected data and freshness for a league.", json!({"type":"object","properties":{"leagueId":{"type":"string"}},"required":["leagueId"],"additionalProperties":false})),
        ("get_dashboard_activity", "Return historical daily collection activity for a league.", json!({"type":"object","properties":{"leagueId":{"type":"string"},"days":{"type":"integer","enum":[7,30]}},"required":["leagueId"],"additionalProperties":false})),
        ("get_market_movers", "Return observed top market movers for a league over 7 or 30 days.", json!({"type":"object","properties":{"leagueId":{"type":"string"},"windowDays":{"type":"integer","enum":[7,30]}},"required":["leagueId"],"additionalProperties":false})),
        ("get_dashboard_currency_summary", "Return current currency rates, volumes and analytics for a league.", json!({"type":"object","properties":{"leagueId":{"type":"string"}},"required":["leagueId"],"additionalProperties":false})),
    ];
    specs
        .into_iter()
        .map(|(name, description, parameters)| {
            json!({
                "type":"function",
                "function":{"name":name,"description":description,"parameters":parameters}
            })
        })
        .collect()
}

fn trend_schema() -> Value {
    json!({"type":"object","properties":{"itemId":{"type":"string"},"leagueId":{"type":"string"},"categoryId":{"type":"string"},"chartDays":{"type":"integer","minimum":1,"maximum":3650},"averageDays":{"type":"integer","minimum":1,"maximum":3650}},"required":["itemId","leagueId","categoryId"],"additionalProperties":false})
}
