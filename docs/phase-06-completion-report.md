# Phase 06 completion report — Dashboard and Market Explorer

Date: 17 December 2026

Branch: `feature/phase-06-dashboard-explorer`

Phase 05 merge into `main`: `ea0d3e7` (`merge: integrate Phase 05 permissions and security`)

Phase 06 implementation commit: `3bc4fb617cc2513902232bb7c0e6861ee7073d84` (`feat: implement market dashboard and explorer`)

## Targeted data-integrity corrections

- Market Explorer now rejects minimum/maximum valuation filters and lowest/highest valuation sorting unless one reference currency is selected. The error explains that a denomination is required. The UI disables those two sort options, explains the requirement, and resets a price sort to item name if the user returns to All currencies. Name, listing-count, and observation-time sorts remain available.
- Dashboard current-rate counts, category counts, latest valid rate time, and currency summary now use the conversion service rule: rate is finite and strictly greater than zero. The collected current rate rows and historical snapshots remain unchanged.
- Regression coverage uses simultaneous divine and chaos item prices to prove cross-denomination sorting/bounds are rejected, verifies non-price sorts remain available, and covers zero, missing, infinite, negative (rejected by the existing schema), and valid positive exchange rates. Newer invalid rates do not affect counts, categories, currency summary, or latest-valid time.

## Delivered

### Overview dashboard

- Replaced the Overview placeholder with league-aware market coverage, valid exchange rates, snapshot history counts, actual observation freshness, and source/job health.
- Added bounded seven- and thirty-day price/currency snapshot activity using source observation times.
- Added separate increase/decrease movers from current values and saved baselines, requiring matching item/category/source and reference currency.
- Added a current collected currency summary, existing analytics movement, supplied volume, and navigation to Market Explorer and Collection.
- Dashboard cards and panels use actual local SQLite observations; they do not fabricate sample metrics or market volume.

### Market Explorer and item detail

- Added case-insensitive partial item/base-type search, enabled stash category and league filters, exact-denomination valuation bounds, minimum listing count, freshness, allowlisted sorting, and paginated results.
- Search is debounced in the frontend. Rust/SQLite owns filters, sort, count, and page selection; page size is capped at 100 with stable item-ID ties.
- Added current item detail with original valuation, optional existing-service conversion, rate/timestamps, historical analytics, and saved price/conversion history. Original values remain visible when conversion is unavailable.
- Fixed the initial selected item detail request when category filter is “all”.

## Backend and database

Six typed commands were added: `get_dashboard_summary`, `get_dashboard_activity`, `get_market_movers`, `get_dashboard_currency_summary`, `search_market_explorer`, and `get_market_item_detail`. `DashboardService` and `MarketExplorerService` query the existing schema; conversion and analytics calculations delegate to existing services. No migration, dashboard table, derived ranking persistence, or external search request was added.

The Explorer validates every filter, binds values as SQL parameters, and uses a Rust allowlist for order expressions. Its query plan regression test confirms the existing `idx_current_prices_league_category` index is used. Count and page queries apply the same filter set. See [query model](market-query-model.md), [dashboard](dashboard.md), and [Market Explorer](market-explorer.md).

## Visual review

The Windows Tauri development app was launched against a disposable SQLite fixture. The Overview displayed two collected items, one stash category, one valid currency rate, six snapshots, healthy source/job status, and one mover in each direction. The Explorer displayed both items, their original divine prices, chaos conversion, seven-day movement, and two saved observations per item. Screenshots of both screens were captured and reviewed in the desktop session; the Computer Use screenshot output was not available as a workspace file to embed in this report.

## Verification

- `npm ci`: passed earlier in this Phase 06 work; package manifests were not changed.
- `npm test`: 10 passed across 5 files.
- `npm run build`: passed; Vite reported the existing advisory that the main minified chunk is larger than 500 kB.
- `cargo +stable fmt --manifest-path src-tauri/Cargo.toml --all`: passed.
- `cargo +stable test --manifest-path src-tauri/Cargo.toml --all-targets --locked --offline -- --test-threads=1`: 52 unit tests and 2 integration tests passed.
- `cargo +stable check --manifest-path src-tauri/Cargo.toml --all-targets --locked --offline`: passed.
- Windows Tauri development launch: passed; the app opened from the Phase 06 fixture database after the targeted corrections.
- `cargo +stable build --manifest-path src-tauri/Cargo.toml --release --locked --offline` with `CARGO_TARGET_DIR` set to a temporary isolated path: passed (`Finished release profile`).

An initial parallel Rust test run hit the existing timing-sensitive `collection::tests::cancellation_finishes_active_job_and_stops_inflight_source_work` test; it passed in both serial full-suite runs. An initial release build in the repository target directory could not replace `thoth-mcp.exe` because two pre-existing `thoth-mcp.exe` processes held it open. The isolated release build passed; those service processes were left running.

## Performance observations and limits

- Search and filters stay in SQLite and return one bounded page; the regression test checks the existing league/category index.
- Activity output is bounded to 30 days. Movers are bounded to five per direction. Item history and conversions are bounded to 1,000 records.
- The UI is verified against representative local fixture data and backend empty/populated tests. Stale and unavailable data quality is calculated from source observations and is not refreshed by collection checks. Full interactive review of every filter combination was not performed.
- The production frontend bundle currently triggers Vite’s 500 kB chunk advisory.

## Files changed

- Backend: `src-tauri/src/dashboard/`, `src-tauri/src/market_explorer/`, `src-tauri/src/commands.rs`, `src-tauri/src/lib.rs`.
- Existing service integration: `src-tauri/src/analytics/mod.rs`, `src-tauri/src/conversion/mod.rs`.
- Frontend: `src/features/dashboard/`, `src/features/market-explorer/`, `src/features/market-explorer/MarketExplorerPage.test.tsx`, `src/app/App.tsx`, `src/app/App.test.tsx`, `src/features/analytics/AnalyticsPage.tsx`, `src/features/valuation/ValuationPage.tsx`.
- Documentation: `README.md`, `CHANGELOG.md`, `docs/architecture.md`, `docs/implementation-plan.md`, `docs/repository-structure.md`, `docs/dashboard.md`, `docs/market-explorer.md`, `docs/market-query-model.md`, this report.

Phase 06 is complete on its feature branch. It has not been merged to `main`; Phase 07 has not started.
