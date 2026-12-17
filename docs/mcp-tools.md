# MCP tools and resources

All tools read locally collected data through the existing Rust services. Inputs are validated and bounded. Results include `sourceId`, `observationTimestamp`, and `qualityStatus` metadata, plus structured data. No tool accepts a URL, starts a refresh, or changes state.

Resource responses distinguish `retrievedAt` (when THOTH generated the response), `observationTimestamp` (the latest saved underlying market observation), and `lastSuccessfulCollection` (collector status). Retrieval time never substitutes for market observation time; resources without market observations report `unavailableSourceData`.

## Tools

| Tool | Purpose |
|---|---|
| `get_leagues` | List locally known leagues. |
| `get_market_overview` | Summarize categories, source health, last collection, item/rate coverage, and freshness for a league. |
| `search_market_items` | Partial-name search in a league/category with bounded pagination. |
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

Historical valuation conversion is available through an additional `convert_historical_item_price` tool. `discover_currencies` returns currencies dynamically found in collected data for use in client selectors.

## Resources

| URI | Contents |
|---|---|
| `thoth://leagues` | Locally known leagues. |
| `thoth://market/overview` | Per-league item/rate coverage and collection information. |
| `thoth://market/categories` | Supported categories. |
| `thoth://sources` | Source health and category support. |
| `thoth://collection/status` | Recent safe collection status. |
| `thoth://configuration/summary` | Nonsensitive product/mode/category summary. |

Watchlist tools, arbitrary internet requests, collection controls, and state-changing MCP tools are out of scope. Internal SQL, raw errors, database paths, and secrets are not returned.
