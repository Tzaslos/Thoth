# MCP tools and resources

All tools and resources verify the registered client and required per-client permission in Rust. Read tools use locally collected data. Inputs are validated and bounded. Results include `sourceId`, `observationTimestamp`, and `qualityStatus` metadata, plus structured data.

Resource responses distinguish `retrievedAt` (when THOTH generated the response), `observationTimestamp` (the latest saved underlying market observation), and `lastSuccessfulCollection` (collector status). Retrieval time never substitutes for market observation time; resources without market observations report `unavailableSourceData`.

## Tools

| Tool | Purpose |
|---|---|
| `get_leagues` | List locally known leagues. |
| `get_market_overview` | Summarize categories, source health, last collection, item/rate coverage, and freshness for a league. |
| `search_market_items` | Partial-name search in a league/category with bounded pagination. |
| `get_item_attributes` | Read locally collected poe.ninja source attributes and modifier groups for an item found through search. Uses `market.read`; never triggers collection. Metadata is not the random rolls for an individual trade listing. |
| `get_item_price` | Return a saved original valuation and its source metadata. |
| `get_item_valuation` | Return original valuation and optionally converted valuation. |
| `convert_item_price` | Explicitly convert a current valuation to a supported currency. |
| `get_currency_rates` | Return collected current rates and associated primary/volume valuation data. |
| `get_price_history` | Read paginated item valuation snapshots within a time range. |
| `get_currency_history` | Read currency exchange-rate history within a time range. |
| `get_market_trends` | Return Rust-computed historical movement and average statistics. |
| `get_item_volatility` | Return the existing volatility calculation and data quality. |
| `get_data_sources` | Return configured source, supported categories, source health and freshness. |
| `get_collection_status` | Return recent job status and safe event summaries. |
| `request_market_refresh` | Request a supported poe.ninja refresh through the existing collection service, subject to `market.refresh`, global network mode, per-client source grant or approval, and rate limits. |

Historical valuation conversion is available through an additional `convert_historical_item_price` tool. `discover_currencies` returns currencies dynamically found in collected data for use in client selectors.

### Watchlists and advanced analytics

| Tool | Required permission | Purpose |
|---|---|---|
| `list_watchlists` | `watchlist.read` | List local watchlists and summary counts. |
| `get_watchlist` | `watchlist.read` | Read a watchlist and current entry valuations. |
| `manage_watchlist` | `watchlist.write` | Create, update, archive, restore, or soft-delete a watchlist. |
| `manage_watchlist_item` | `watchlist.write` | Add, remove, copy, or move by stable item/league/category IDs. |
| `get_watchlist_analytics` | `watchlist.analytics.read` | Return coverage and optional bounded historical portfolio values. |
| `manage_price_alert` | `watchlist.write` | Create, update, enable, disable, or delete an alert rule. |
| `get_price_alerts` | `watchlist.read` | Read alert events and filter unacknowledged events. |
| `acknowledge_price_alert` | `watchlist.write` | Acknowledge selected alert event IDs. |
| `compare_market_items` | `market.analytics.read` | Compare up to ten items with existing analytics and conversion services. |
| `get_category_analytics` | `market.analytics.read` | Report category counts and observation coverage. |

Watchlist mutations record client ID, transport, operation, related stable IDs, result, and error/validation detail in `watchlist_audit`. Price alert thresholds require a currency; converted comparisons require an available current conversion. Historical portfolio inputs include a maximum 366-day period and membership mode. See [watchlists](watchlists.md), [alerts](price-alerts.md), and [portfolio valuation](portfolio-valuation.md).

## Resources

| URI | Contents |
|---|---|
| `thoth://leagues` | Locally known leagues. |
| `thoth://market/overview` | Per-league item/rate coverage and collection information. |
| `thoth://market/categories` | Supported categories. |
| `thoth://sources` | Source health and category support. |
| `thoth://collection/status` | Recent safe collection status. |
| `thoth://configuration/summary` | Nonsensitive product/mode/category summary. |

`request_market_refresh` accepts a supported league, optional enabled category IDs, and an approval ID for an Ask-mode retry. It never accepts a URL, HTTP method or headers. Read permission groups and network policy are documented in [client permissions](client-permissions.md) and [network access policy](network-access-policy.md). Arbitrary internet requests and trading remain out of scope. Watchlist operations are exposed through permission-checked MCP tools. Internal SQL, raw errors, database paths and secrets are not returned.
