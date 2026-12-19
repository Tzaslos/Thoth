# THOTH architecture

Status: Architecture proposal based on the approved Technical Implementation Specification v1.0, dated 17 December 2026. Implementation records through Phase 11 are appended below; later phase boundaries remain in effect.

## System boundaries

## Phase 11 — appearance architecture

The frontend theme engine (`src/lib/theme`) resolves persisted appearance settings into CSS custom properties before React mounts and reapplies them when settings or the OS color scheme change. Existing `app_settings` storage is used through validated Tauri settings commands; appearance does not introduce a separate database. Components, navigation, overlays and Recharts consume semantic surface, text, accent, status and chart tokens. Presets supply independent dark and light palettes; user-defined background/surface/border values remain independent per mode.

THOTH owns collection, source validation, normalized market records, SQLite persistence, retention, calculations, permissions, and audit history. The desktop interface and MCP clients are consumers of these capabilities. Collection and MCP services must have lifecycles independent of the desktop window and of any AI client.

```text
Documented public market APIs
          |
          v
Rust source adapters -> collection scheduler / validation
          |                         |
          +-----------> Rust domain and analytics
                                    |
                                    v
                             SQLite database
                              /           \
                 Tauri commands          MCP service
                      |              /             \
               React / TypeScript  stdio       Streamable HTTP
                                      AI clients     Tailscale clients
```

Keep source-specific API models behind adapters. MCP schemas and desktop views consume stable application-domain types rather than poe.ninja response formats. Rust is authoritative for collection, persistence, validation, permissions, and market calculations. TypeScript handles presentation and invokes explicit backend commands.

## Deployment modes

- **Standalone:** Desktop, local service processes, MCP stdio, and local SQLite database run on the gaming PC. Local collection is optional.
- **Central:** The MinisForum owns collection and the authoritative database. The gaming PC connects to explicitly configured central HTTP services.
- **Hybrid:** The gaming PC retains an independent local database and may read or use configured central services. No automatic bidirectional database synchronization is introduced.

On the MinisForum, collection and MCP HTTP must continue when the optional desktop interface closes. Never share a SQLite database file over a network drive.

## Network and trust boundaries

- Loopback HTTP binds to `127.0.0.1` by default.
- Remote HTTP is opt-in, addressed explicitly (intended to use a configured Tailscale address), authenticated, and origin-validated. Do not bind to `0.0.0.0` by default or expose a public endpoint by default.
- Use MCP Streamable HTTP; do not add deprecated HTTP+SSE as a new transport.
- stdio reserves stdout for MCP protocol traffic; diagnostic logs go to stderr.
- AI tools cannot submit arbitrary URLs, change their own permissions, or retrieve secrets through resources.
- External connections are HTTPS-only and constrained by domain allowlists, resolved-address checks, timeouts, response-size limits, rate limits, and audit records. Reject loopback/private-network destinations for externally supplied URLs; tool arguments should not accept arbitrary URLs at all.
- Audit requesting client, source, endpoint, timestamp, permission decision, status, duration, and failure reason without recording credentials.

Phase 05 resolves client identity through a registered `THOTH_MCP_CLIENT_ID` for stdio and a per-client bearer token for loopback HTTP. The Rust permission service gates every MCP tool and resource. Disabled, Ask and Approved sources modes apply only to AI initiated external requests; scheduled collection remains under its existing settings. The HTTP listener remains loopback-only.

## Collection and source handling

The first source is poe.ninja's documented public PoE2 economy API only. Do not use browser scraping, private profiles, authentication, stash access, or undocumented endpoints. Implement an adapter boundary so source changes do not affect MCP contracts. Respect ETag and other HTTP cache headers, source rate limits, and source update cadence; identify THOTH with a descriptive User-Agent.

Discover leagues and categories dynamically where possible. Handle unavailable category/league combinations without treating them as source corruption. Initial currency categories: Currency, Fragments, Abyss, UncutGems, LineageSupportGems, Essences, SoulCores, Idols, Runes, Ritual, Expedition, Delirium, Breach, Verisium, and Forgemarks. Initial stash categories: UniqueWeapons, UniqueArmours, UniqueAccessories, UniqueFlasks, UniqueCharms, UniqueJewels, UniqueSanctumRelics, UniqueTablets, and PrecursorTablets.

The collector retrieves leagues, resolves enabled categories, fetches market data, validates and normalizes it, updates current values, appends immutable historical snapshots, records job/source health, and retries according to bounded configured behavior. User settings govern interval, source/category/league enablement, automatic/manual runs, retry policy, and request concurrency.

## Persistence and analytical rules

SQLite is authoritative for each installation. Use versioned migrations, transactions for collection writes, and indexes supporting item, league, category, and time lookups. Store source identity, item identity/name, league/category, retrieved and optional source times, original and normalized valuations, and source-provided counts/confidence only where present. Never overwrite history. Do not invent confidence values.

The initial schema covers settings, sources and their status, leagues, categories, items, current prices, snapshots, currency rates, watchlists and entries, collection jobs/logs, network permissions, and network audit. Retention defaults to unlimited. Cleanup previews affected records, preserves current valuations/configuration/watchlists and records required for active calculations, and writes an audit entry. Provide backup and restore.

Rust analytics calculate current/previous prices, absolute and percentage changes, 7/30-day movement, daily and rolling averages, currency ratios and historical movements, and short/long volatility. Methods, windows, missing-data behavior, and minimum-observation requirements must be explicit in code and user-visible results. Sparse observations are reported as insufficient rather than fabricated.

## MCP contracts

The initial tool names are `get_leagues`, `get_market_overview`, `get_item_price`, `search_market_items`, `get_currency_rates`, `get_price_history`, `get_market_trends`, `get_item_volatility`, `get_watchlist`, `manage_watchlist`, `get_data_sources`, and `get_collection_status`. Each receives a validated schema and returns structured, predictable responses with source/timestamp metadata and permission checks. Watchlist mutation is an explicit state-changing operation and must be auditable.

Expose read-only resources for current league information, market coverage, collection/source status, and a nonsensitive configuration summary. MCP runs independently of the desktop. Pin the selected Rust MCP SDK during Phase 04 and validate both transports against its supported protocol version; verify target-client interoperability during Phase 09.

## Desktop and diagnostics

Initial navigation: Dashboard, Market Explorer, Analytics, Watchlists, Collection, MCP Management, Network Permissions, and Settings. The dashboard presents league, overview, currency, movers, watchlist summaries, source availability, collection status, and last successful update. Explorer filters/searches items by league/category, displays valuations/history, and supports watchlist addition. Analytics presents history, movement, rates, averages, volatility, and category comparisons. Recharts is the initial graph library.

Settings cover deployment/central address, transports, database location, sources, schedules, retention, permissions/client registrations, logs, and backups. Configuration import/export excludes secrets unless the user explicitly chooses otherwise. Maintain separate application, collection, MCP, permission, database, and error logs. Diagnostics export must redact credentials and private information.

## Explicit initial exclusions

No automatic trading, in-game interaction, game-memory reading, player authentication, private stash access, buying/selling, build optimization, crafting recommendations, arbitrary AI web browsing, or automated listing activity.

## Phase 01 implementation record

- By default, the database is placed at `app.path().app_data_dir()/thoth.sqlite3`; the machine-specific `THOTH_DATABASE_PATH` environment variable can override that local path. It is not stored in the repository. Startup creates the parent directory, opens SQLx SQLite with bundled SQLite, enables WAL, foreign keys, and a five-second busy timeout, then applies embedded migrations before exposing backend state.
- The initial `app_settings` table contains validated key/value settings with update timestamps. Migration `0001_initial_settings.sql` seeds standalone deployment mode and informational logging. SQLx tracks migration versions in `_sqlx_migrations`.
- Rust exposes typed `get_app_info`, `get_settings`, and `update_setting` commands. Input limits and key syntax are checked in Rust; errors return a stable error code and message.
- The frontend capability grants `core:default` to the main window only. No filesystem, shell, HTTP, or SQL plugin is enabled. The frontend has no arbitrary network access and stores no database logic.
- Logging uses `tracing` with an environment filter and stderr formatter. Persistent log rotation is not yet configured.
- No collection, external API, market calculation, MCP, or network-permission feature was added.

## Phase 02 implementation record

- The `MarketSource` trait separates source retrieval from collection and persistence. `PoeNinjaSource` owns private serde DTOs and maps them into source-neutral leagues, categories, market observations, and currency-rate observations. The adapter uses only the documented `/leagues`, exchange overview, and stash item overview routes.
- The Rust HTTP layer enforces HTTPS, exact `poe.ninja` host, no redirects, configurable timeout, 4 MiB response cap, descriptive User-Agent, conditional ETag/Last-Modified requests, cache freshness, 304 body reuse, and bounded backoff. HTTP cache bodies and validators are stored locally in `http_response_cache`.
- Migration 0002 adds current-state tables and collection tracking while preserving Phase 01 settings. Market writes occur in per-category SQLite transactions. No immutable price history or analytics was introduced; those remain Phase 03.
- A Tokio collection service performs league discovery, selected-league and enabled-category collection with at most two requests concurrently, manual runs, scheduled runs, and cancellation. The desktop creates the service without binding it to the window lifetime; `thoth-service` runs the same backend independently.
- Typed Tauri commands expose league/category lists, category enablement, manual run/cancel, job status, and source health. Settings drive collection; TypeScript does not access external market URLs.
- The compact Collection page supports manual trigger and status inspection; its configuration lives in Settings. The full market dashboard remains Phase 06.

## Phase 03 implementation record

- Migration `0003_historical_analytics.sql` adds immutable `market_price_snapshots` and `currency_rate_snapshots`, indexed by identity/category/source/time. Phase 02 current tables remain authoritative for latest values. Existing current values are retained, and timestamps are repaired from still-cached source fetches where possible; history is not backfilled.
- HTTP metadata distinguishes fresh 200, cache reuse, and 304. `source_observed_at` is distinct from the collection check time. Only new successful 200 responses create snapshots. Current value writes and snapshots remain in the same category transaction; a stale cached response cannot replace a newer current observation.
- Rust analytics reads bounded records from SQLite. See [analytics methodology](analytics-methodology.md) for movement, sample means, log-return volatility, and insufficient/stale data behavior.
- Retention defaults to unlimited; configured cleanup counts and deletes only snapshots, requires an explicit UI confirmation, executes transactionally, and records a collection log entry. See [retention policy](retention-policy.md).
- The Analytics view keeps stash valuations and currency exchange rates separate and renders saved observations and rolling averages with Recharts. It does not fetch market data itself.

## Phase 04 implementation record

- The project MSRV is Rust 1.88.0. Dependencies are locked to a Rust-1.88-compatible graph; `rmcp` is exactly 3.15.0 with macros, schema, server, stdio and Streamable HTTP server features only.
- The independent `thoth-mcp` binary initializes the same local database and migrations as desktop/service processes, without starting collection. It exposes stdio and loopback-only Streamable HTTP at `/mcp` (default port 13306). Stdout is reserved for protocol messages. Phase 04 has no non-loopback mode, authentication, per-client permission system, or state-changing tool.
- Thirteen specification tools and six read-only resources call existing Rust analytics/database services. Current and historical conversion use the game's collected exchange map, preserve the original valuation, and return quality and observation metadata. Currency choice is discovered from local records. Migration 0004 links current price rows to matching collection jobs, adds indexed exchange lookup and local preferred-display-currency storage, and leaves immutable snapshots unchanged. Missing legacy reference metadata is resolved from saved exchange snapshots at read time.
- The Valuation page searches saved items, shows original and converted amounts, supports local display-currency preference, and charts stored historical conversions. See the Phase 04 completion report for compatibility and test evidence.

## Phase 06 implementation record

- `DashboardService` provides bounded, league-scoped summary, activity, movers, and currency-summary reads over existing current and snapshot tables. Snapshot activity uses market observation timestamps; movers require matching item/category/source/reference denomination and saved baselines. No derived market index or dashboard table was added.
- `MarketExplorerService` validates typed filters and uses parameterized SQLite queries over current prices, items, and enabled stash categories. Sort expressions are allowlisted, results are server-paginated (maximum 100), and ties use item ID. The query plan uses the existing league/category index.
- Six typed Tauri commands expose dashboard and item browsing. Item detail delegates currency conversion and historical analytics to existing Rust services; the frontend remains a presentation client.
- The Overview page and Market Explorer use the existing dark React/Tailwind/Recharts UI. The dashboard displays actual snapshots, movers, currency rates, source health, and collection jobs. The Explorer preserves original values while showing optional conversion and bounded saved history.
- See `dashboard.md`, `market-explorer.md`, `market-query-model.md`, and `phase-06-completion-report.md` for query and test details.

## Phase 08 assistant and voice

Migration 0007 stores local conversations/messages, a fixed desktop assistant identity with five read permissions, manually tested model capability, and optional retained-audio file metadata. The assistant uses the existing Analytics, Conversion, Dashboard, Database, and Permission services through an internal allowlisted tool executor; it does not call the local MCP HTTP server. Lemonade requests are restricted to numeric loopback HTTP addresses. Model tool calling is enabled only after an actual selected-model probe succeeds. See [assistant architecture](assistant-architecture.md), [permission boundary](assistant-permissions.md), and [privacy rules](assistant-privacy.md).

Push-to-talk audio is requested only from an explicit microphone action and converted to mono PCM16 WAV at 16 kHz before Lemonade Whisper. Speech synthesis stays behind a Rust provider interface: Kokoro uses Lemonade locally; ElevenLabs is separately consent-gated and receives only requested response text. API credentials are stored in Windows Credential Manager. There is no cloud LLM fallback or always-on microphone.
# Phase 07 watchlists and alerting

Migration 0006 extends the local SQLite store with watchlists, stable market-item entries, historical membership timestamps, alert rules/events, and mutation audit. Desktop commands and MCP tools call the same `WatchlistService`; MCP callers are authorized against `watchlist.read`, `watchlist.write`, or `watchlist.analytics.read`. Market conversion stays in `ConversionService`, and trends use `AnalyticsService`.

Alert evaluation runs after fresh stash observations are persisted by the existing collector. It excludes cache replays and stale observations, stores rule crossing state with event insertion, and deduplicates on rule/source timestamp. It does not add a scheduler. Watchlist deletion is soft so membership, audit, and alert history remain interpretable; market snapshots remain untouched.
# Phase 10 item metadata

Item attributes reuse `market_items.metadata_json` normalized from the existing poe.ninja public market adapter. The Rust `MarketItemAttributes` parser bounds stored payload size, groups, and text; it keeps modifier objects intact and degrades malformed metadata to an unavailable status without failing valuation/detail responses. Collection merges newly supplied JSON keys into existing metadata so partial or omitted optional fields do not erase prior values. Market Explorer, Watchlists, Tauri commands, and MCP call the shared `MarketExplorerService`; none starts a separate collector or external lookup. See [item metadata](item-metadata.md) and [modifier inspector](modifier-inspector.md).

# Remote inference deployment

Phase 09 adds an optional standalone `thoth-host.exe` gateway. The gateway listens only on `127.0.0.1`, uses its own host registry database, and proxies approved inference to Lemonade's loopback API. Tailscale Serve may provide private HTTPS access to that gateway. Client databases, market tools and permissions remain local; see [remote AI architecture](remote-ai-architecture.md).
