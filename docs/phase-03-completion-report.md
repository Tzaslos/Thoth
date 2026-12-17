# THOTH Phase 03 completion report

**Phase:** Historical pricing and market analytics
**Branch:** `feature/phase-03-historical-analytics`
**Repository:** [Tzaslos/Thoth](https://github.com/Tzaslos/Thoth)

## Delivered

- Added migration `0003_historical_analytics.sql` with immutable, indexed, unique `market_price_snapshots` and `currency_rate_snapshots`, preserving Phase 02 current-value tables and existing records.
- Added source fetch metadata distinguishing fresh HTTP 200, cached 200, and 304. New 200 observations snapshot transactionally with current values; cache/304 retains original observation time and does not create history or advance current values. Migration repairs Phase 02 current timestamps from retained HTTP cache fetch timestamps where possible.
- Added bounded database history queries and Rust analytics commands for item and exchange records. Calculations cover latest/previous change, 7/30-day baselines, observation-sample averages, trailing averages, sample standard deviation of successive log returns, and freshness/quality status.
- Added an Analytics page with separate stash and currency modes, league/category/search/range controls, Recharts line history, average overlay, movement KPIs, and observation freshness/count. Market-wide mover rankings are not included.
- Added default-unlimited retention policy settings with day/month/year support, preview counts, explicit confirmation, transactional snapshot-only cleanup, and cleanup log records.
- Updated README, CHANGELOG, architecture, Phase 02 database notes, and implementation plan. Added historical data, methodology, and retention documents.

## Verification

- `cargo test --manifest-path src-tauri/Cargo.toml`: **33 passed** (currency quality correction).
- `cargo check --manifest-path src-tauri/Cargo.toml --all-targets`: passed.
- `cargo build --manifest-path src-tauri/Cargo.toml --release`: passed.
- `npm test`: **3 passed**.
- `npm run build`: passed. Vite reports a 694.55 kB minified JS bundle warning; build succeeds.
- `npm ci`: completed; npm reported **0 vulnerabilities**.
- Phase 02 migration-upgrade test verifies current valuation preservation and timestamp repair from cache without backfilling history. Cache/304 tests verify source timestamps and snapshot uniqueness. Retention tests verify confirmation and current-value preservation.

### Currency quality correction

Currency data-quality counts and latest-observation/freshness timestamps use only finite, non-negative exchange rates. No valid rates yields `unavailableSourceData`; stale valid rates remain stale even when a newer row has no rate; fresh data with fewer than two valid rates is insufficient. Volatility freshness follows the latest valid exchange-rate observation. Primary and volume valuations continue to come from their own stored fields. Regression coverage includes a missing latest rate after a valid rate, no valid rates, and a missing newer record after a stale valid rate.

Non-finite or negative rates are also returned as unavailable in the latest exchange-rate display field, while primary and volume valuations remain independently available.

## Limitations

- Historical series start with observations collected after migration. Phase 02 retained current values, not a reconstructable price history.
- Timestamp repair only applies where a matching cached response is still present.
- Analytics requests are bounded to 10,000 observations and charts to 1,000 points. Averages are sample-based, not time-weighted; volatility is not annualized.
- The dashboard does not yet rank market-wide movers; this phase provides per-item/per-currency analysis and snapshot counts.
- Backup/restore remains outside this Phase 03 implementation.

## Git result

Commit SHA and final remote status are recorded after pushing this report with the Phase 03 implementation.
