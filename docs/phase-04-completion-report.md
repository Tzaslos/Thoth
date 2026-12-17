# Phase 04 completion report — MCP server and currency conversion

Date: 17 December 2026

Repository: `Tzaslos/Thoth`

Branch: `feature/phase-04-mcp-conversion`

Phase 03 merge to `main`: `0cec2f8`

Phase 04 MSRV commit: `b53fe60`
Phase 04 implementation commit: `ba768d2` (`feat: implement MCP server and game currency conversion`)

## Scope delivered

- Raised `src-tauri/Cargo.toml` MSRV to Rust 1.88.0 in a separate commit. Installed Rust 1.88.0 without changing the global default. A Rust 1.88-compatible lockfile resolution was used where newer dependencies had raised their individual minimums.
- Pinned official Rust MCP SDK `rmcp = 3.15.0`, disabling default features and selecting `macros`, `schemars`, `server`, `transport-io`, and `transport-streamable-http-server`.
- Added standalone `thoth-mcp --stdio` and `thoth-mcp --http`, using the same database path and migrations as the desktop. It starts no collection scheduler. stdio protocol output stays on stdout; diagnostics go to stderr. HTTP binds only to `127.0.0.1`, default port 13306, configurable with `THOTH_MCP_PORT`, at `/mcp`.
- Implemented the 13 specification tools: `get_leagues`, `get_market_overview`, `search_market_items`, `get_item_price`, `get_item_valuation`, `convert_item_price`, `get_currency_rates`, `get_price_history`, `get_currency_history`, `get_market_trends`, `get_item_volatility`, `get_data_sources`, and `get_collection_status`. Supplemental `discover_currencies` and `convert_historical_item_price` tools support dynamic selection and explicit historical conversion.
- Added all six requested read-only resources: `thoth://leagues`, `thoth://market/overview`, `thoth://market/categories`, `thoth://sources`, `thoth://collection/status`, and `thoth://configuration/summary`. Resource JSON includes source, observation time, and freshness metadata.
- Added `src-tauri/src/conversion/` and Tauri commands for dynamic currency discovery, current valuation conversion, and saved historical valuation conversion. The UI and MCP share this Rust service; TypeScript only presents returned values.
- Added the Valuation page with local item search, league/category selection, dynamically discovered currencies, original/converted values, timestamps/quality, saved currency preference, and stored historical conversion chart.
- UI description: the compact page places league/category/search/currency controls above a saved-item results list and selected-item detail cards for original valuation, converted valuation, applied rate, listings, and both timestamps; a separate lower chart shows original and available converted history.

## Conversion and actual local data

The [poe.ninja API reference](https://poe.ninja/docs/api) describes `core.primary` as the line-value reference and `core.rates` as each currency's rate against it. THOTH uses that rate directly as target units per primary unit: `converted = original × target-units-per-primary`. It does not invert the rate. Rates must be finite and strictly positive; current item/rate data must be within 24 hours. Historical matching uses same-job exchange data when temporally compatible, otherwise the latest preceding same-league/source rate no more than 24 hours old. It never uses a future exchange observation.

I inspected the existing user database read-only and then tested through `thoth-mcp` against an isolated SQLite backup, so migration 0004 did not write to the original database. The copied database contained a `Temporalis Silk Robe` observation of 899.7 Divine at `2026-12-17T13:53:20Z`; its same-job Chaos rate was 25.34 Chaos per Divine at `2026-12-17T13:53:19Z`. MCP returned 22,798.398 Chaos, retained the 899.7 original value, reported `available`, and identified `latestCompatible` matching. The isolated migration also confirmed legacy NULL reference-currency fields can be resolved from collected exchange snapshots without updating immutable Phase 03 snapshots.

## Migration

Migration `0004_currency_conversion.sql` adds collection-job linkage to current price records, backfills that link when an exact saved snapshot exists, fills current reference-currency metadata where already available, and adds an indexed exchange snapshot lookup plus `preferred_display_currency`. It preserves price/rate values and does not update immutable historical snapshots. Conversion resolves missing historical reference metadata from collected currency snapshots at read time.

## Verification

- Pre-MCP Rust 1.88 gate: 33 existing tests passed; all-target check and Windows release app build passed.
- Final Rust 1.88 all-target test suite: **39 passed, 0 failed** (37 library tests, 2 transport integration tests; other binaries had no unit tests).
- Rust 1.88 `cargo check --all-targets --locked`: passed.
- Rust 1.88 `cargo build --release --bins --locked`: passed for Windows targets including `thoth`, `thoth-service`, and `thoth-mcp`.
- Frontend tests: **6 passed** across 3 files.
- Frontend production build: passed (Vite emitted its existing large-chunk advisory).
- MCP integration: stdio initialize, tools/resources discovery, input/output schema checks, resource read, multiple tool calls, and stdout protocol-only checks passed. Streamable HTTP initialize/notification, tools/resources, calls from multiple clients, invalid-method errors, origin rejection, and loopback binding passed.
- Dependency resolution and pinned SDK were checked with Cargo under Rust 1.88. The project lockfile is committed with the feature implementation.
- `npm ci` completed with zero reported vulnerabilities.

## Client connection

For Codex or another host supporting stdio, register the absolute `thoth-mcp.exe` path with argument `--stdio`; an example is in [client setup](mcp-client-setup.md). An HTTP client may connect to `http://127.0.0.1:13306/mcp` while the process runs with `--http`. Compatible local-model hosts use the same transports; THOTH does not require a provider SDK or API key. No independent external client application was available in this environment, so host-specific interoperability beyond protocol-level integration tests remains unverified.

## Known limits and exclusions

- HTTP is local-only and unauthenticated. Do not expose or forward it. Remote access, per-client permissions, and Tailscale are not implemented.
- MCP does not trigger collection or accept arbitrary network URLs. It reads the local database only.
- Historical conversion requires retained snapshots and a compatible saved exchange observation. Phase 03 did not reconstruct history from before snapshot collection began.
- Rates absent, invalid, or outside the supported freshness/matching window result in an unavailable/stale conversion; original valuations remain visible.
- Watchlists and Phase 05 functionality were deferred at the time of Phase 04 implementation. Phase 04 was subsequently merged to `main` as recorded in the follow-up below.

## Files changed

Added migration 0004; standalone `thoth-mcp` binary and MCP server module; conversion service module and tests; MCP transport integration tests; Valuation page and frontend tests. Updated Cargo manifests/lockfile, Rust database/commands/lib/tests, app navigation, README, CHANGELOG, architecture, dependency, implementation-plan, and repository-structure docs. Added MCP server/tool/client and currency-conversion guides.

## Git result

The feature branch is pushed to `origin`. Final implementation SHA and clean status are recorded in the delivery summary.

## Follow-up: Phase 04 merge and Phase 05 branch

Phase 04 plus the resource timestamp correction was merged to `main` using normal merge commit `2f5ce8ee6da172758dcc4051c9845b502d02b95b`, then pushed. The Phase 05 work branch was created from that main commit as `feature/phase-05-permissions-security`. Phase 05 changes are kept on that feature branch.

## Follow-up: Tauri npm/Rust version alignment

The npm API dependency now uses `~2.11.1` and the CLI uses `~2.11.5`, matching the Rust `tauri` 2.11.6 minor line while keeping patch-level updates constrained to 2.11. `npm ci` completed with zero reported vulnerabilities. Frontend tests (6), frontend production build, and Rust all-target tests (39) passed. `npm run tauri dev` compiled and launched the desktop window without printing the Tauri version mismatch warning. The Rust toolchain and `rmcp = 3.15.0` remain unchanged.

## Follow-up: MCP resource observation timestamps

Resource envelopes now distinguish response `retrievedAt`, latest saved market `observationTimestamp`, and collector `lastSuccessfulCollection`. Configuration and resources without saved market observations return `unavailableSourceData`; reading an old observation no longer makes it fresh. Regression tests cover stale observations, empty data, configuration resources, and an empty market-overview read. The final Rust all-target suite passed **42 tests** (40 library tests and 2 MCP transport integration tests).
