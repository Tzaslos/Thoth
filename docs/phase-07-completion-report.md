# THOTH Phase 07 Completion Report

**Phase:** Watchlists and Advanced Analytics
**Branch:** `feature/phase-07-watchlists-analytics`
**Status:** Implementation and verification complete; pushed to the feature branch. The branch has not been merged into `main`.

## Delivered

- Added database migration `0006_watchlists_analytics.sql` for watchlists, membership history, alert rules and events, and mutation audit records. Removing a tracked item and deleting a list preserve history; active membership is protected against duplicates.
- Added Rust watchlist services and desktop commands for list lifecycle, tracking and editing entries, copying/moving entries, portfolio summaries and history, item comparisons, alert rules, event history, and acknowledgement.
- Added price-above, price-below, target-reached, and percentage movement alerts. Evaluation follows fresh persisted collection only, validates observation age and price, converts denominations through `ConversionService`, detects threshold crossings, and deduplicates by rule and source observation. Events retain rule type and valuation details after rule deletion.
- Added portfolio coverage and historical valuation for historical or current membership. Historical conversion uses saved observations, missing values are not interpolated, and requests are limited to 366 days with at most 500 observations per item.
- Added category analytics and watchlist MCP tools. MCP operations use the existing permission service; writes share the desktop service and are audited. Category snapshot scans are capped at 20,000 records, and price medians/movement comparisons require a common denomination.
- Added the Watchlists page, navigation, unread alert badge, Market Explorer tracking action, entry editing and transfer actions, portfolio history chart, alert centre, and comparison table.
- Corrected the portfolio summary so it never aggregates original prices across denominations. Without an explicit display currency it reports coverage, while the estimated total remains unavailable. The UI now renders backend summary counts and totals.
- Updated user documentation, architecture, repository structure, implementation plan, changelog, README, and MCP tool documentation.

## Verification

| Check | Result |
|---|---|
| `cargo fmt --check` | Passed |
| `cargo test --all-targets -- --test-threads=1` | Passed: 57 library tests and 2 MCP transport integration tests; no failures |
| `cargo check --all-targets` | Passed |
| `npm test` | Passed: 6 test files, 11 tests |
| `npm run build` | Passed; Vite reports the existing 809.82 kB minified JavaScript chunk warning (over its 500 kB advisory threshold) |
| `npm run tauri:build` (Windows, isolated `CARGO_TARGET_DIR`) | Passed; produced MSI and NSIS installers |
| `npm run tauri:dev` | Started successfully during implementation; no startup panic observed |
| Watchlists screen review | Reviewed in the desktop session: empty state, navigation/sidebar, list creation and portfolio layout rendered. No screenshot file was saved with the repository. |

The isolated release build was used because existing MCP processes held the shared release executable open; those processes were left running. The default build output was not overwritten.

## Coverage and known limitations

- The price comparison UI is a common-currency table; it does not draw a multi-item trend chart.
- Category analytics inspect at most 20,000 recent snapshots. Historical portfolio requests are capped at 366 days and 500 observations per item.
- Alert events appear in THOTH's alert centre; external push or email notification providers are not included.
- New Rust service regressions cover membership uniqueness/history, archived-list restrictions and target currency, price alert crossing/deduplication, percentage baseline currency/window, and the no-cross-currency portfolio total. The MCP transport suite verifies initialization and tool/resource serving; there is no new dedicated integration test for every individual watchlist MCP tool contract.
- Visual review was performed, but an image artifact was not captured or committed.

## Files added or changed

- Migration and backend: `src-tauri/migrations/0006_watchlists_analytics.sql`, `src-tauri/src/watchlists.rs`, `src-tauri/src/collection/service.rs`, `src-tauri/src/commands.rs`, `src-tauri/src/conversion/mod.rs`, `src-tauri/src/db_tests.rs`, `src-tauri/src/lib.rs`, `src-tauri/src/mcp.rs`, `src-tauri/src/permissions/mod.rs`.
- Frontend: `src/app/App.tsx`, `src/features/market-explorer/MarketExplorerPage.tsx`, `src/features/watchlists/WatchlistsPage.tsx`, `src/features/watchlists/WatchlistsPage.test.tsx`.
- Documentation: `README.md`, `CHANGELOG.md`, `docs/architecture.md`, `docs/implementation-plan.md`, `docs/mcp-server.md`, `docs/mcp-tools.md`, `docs/repository-structure.md`, `docs/watchlists.md`, `docs/price-alerts.md`, `docs/watchlist-analytics.md`, `docs/portfolio-valuation.md`.

## Git delivery

Implementation commit: `74aef4c`.
Completion-report commit: recorded in the follow-up documentation commit.
Remote: `origin/feature/phase-07-watchlists-analytics`.
