# THOTH Phase 02 Completion Report

**Date:** 2026-12-17

**Repository:** [Tzaslos/Thoth](https://github.com/Tzaslos/Thoth)

**Branch:** `feature/phase-02-market-collection`

## 1. Repository and branch status

Phase 02 is implemented and pushed to `origin/feature/phase-02-market-collection`. It has not been merged into `main`.

- Phase 01 integration merge on `main`: `c1a321dae33df3f21879bfde0d5dea36c91fdc61`
- Phase 02 implementation commit: `6c8e9eef3eca8fbd8d869133f021eed0e9535ff2`
- Startup follow-up commits: `64e8da2b1610ff64d726fc44a766845f918b95be` and `42012275bb0a6b3403a48bd870b8deaa64522ea4`

## 2. Verified API endpoints and categories

The Rust adapter uses the documented PoE2 economy endpoints exclusively:

- `GET /poe2/api/economy/leagues`
- `GET /poe2/api/economy/exchange/current/overview?league={league}&type={type}`
- `GET /poe2/api/economy/stash/current/item/overview?league={league}&type={type}`

The [poe.ninja API reference](https://poe.ninja/docs/api) documents these economy endpoints, their response fields, supported types, and cache guidance. League discovery is dynamic. The API has no separate category-discovery endpoint, so the documented category types are seeded in migration 0002.

Supported exchange categories: Currency, Fragments, Abyss, UncutGems, LineageSupportGems, Essences, SoulCores, Idols, Runes, Ritual, Expedition, Delirium, Breach, Verisium, Forgemarks.

Supported stash categories: UniqueWeapons, UniqueArmours, UniqueAccessories, UniqueFlasks, UniqueCharms, UniqueJewels, UniqueSanctumRelics, UniqueTablets, PrecursorTablets.

## 3. Normalized market record example

This fixture demonstrates the normalized exchange shape. The primary valuation is distinct from the exchange ratio and volume fields:

```json
{
  "currencyId": "chaos",
  "currencyName": "Chaos Orb",
  "referenceCurrency": "divine",
  "exchangeRate": 28.68,
  "primaryValue": 0.0349,
  "volumePrimaryValue": 189.4,
  "maxVolumeCurrency": "divine",
  "maxVolumeRate": 0.0349
}
```

## 4. Database migrations

- `0001_initial_settings.sql` remains the Phase 01 settings migration.
- `0002_market_collection.sql` adds data sources, leagues, market categories, market items, current market prices, currency rates, collection jobs/logs, and persistent HTTP cache data.

The Phase 01 settings are preserved. Market writes are transactional and current rows are upserted, avoiding duplicates on repeat collection. No immutable historical price snapshots were introduced; those belong to Phase 03. Migration SQL is pinned to LF in `.gitattributes` so Windows checkouts preserve SQLx checksums.

## 5. Automated verification

- Rust: **22 tests passed**, including adapter normalization, cache validators and HTTP 304, retry bounds, host/scheme enforcement, migration from a Phase 01 database, transactional rollback, repeat collection, partial failure, cancellation, and concurrency capped at two.
- Frontend: **3 tests passed**.
- `npm ci`: completed; npm reported **zero vulnerabilities**.
- `npm run build`: TypeScript and Vite production build passed.
- `cargo check --all-targets`: passed.
- `cargo build --release --bins`: passed.
- Tauri dev startup was launched and stayed running after the Windows binary-selection, managed-state lifecycle, and migration checksum fixes. The existing database retained its 10 settings and had both migrations applied with 24 categories present.

## 6. Controlled live API check

On 2026-12-17, `thoth-service --live-check` used a temporary database and checked league discovery plus one exchange and one stash overview:

- Current league returned: `Conquerors of Wraeclast`.
- Currency exchange: HTTP 200; 53 normalized lines and rates.
- UniqueWeapons stash: HTTP 200; 178 normalized items.
- Sample source identifiers: currency `alch`; stash item `Runeseeker's Call`.
- The temporary database was removed after the check. Live counts and league availability can change.

## 7. Application startup

Desktop development from the repository root:

```powershell
npm ci
npm run tauri:dev
```

The equivalent npm CLI form `npm run tauri dev` also selects the desktop binary through Cargo's `default-run = "thoth"` setting.

To run collection without the desktop window:

```powershell
cargo build --release --manifest-path src-tauri/Cargo.toml --bin thoth-service
src-tauri/target/release/thoth-service.exe
```

Pass `--once` for one configured collection cycle or `--live-check` for a controlled endpoint check. The service uses `THOTH_DATABASE_PATH` when set, otherwise the per-user app-data database.

## 8. Known limitations

- poe.ninja describes its public API as having no stability guarantee or SLA; API fields/routes may change.
- Category types are known from documentation rather than a discovery feed. Availability varies by league, and unavailable category responses are logged.
- League responses expose `id` and `name` without an explicit active flag. Returned leagues are treated as currently available.
- This phase stores current valuations and collection job history only. Historical snapshots, analytics, charts, watchlists, MCP, and trading are out of scope.
- Request timeout, retry limit, and User-Agent contact values take effect after restarting the desktop/service. Schedule and selection settings are loaded on the next scheduler cycle.

## 9. Files changed

- **Project docs:** `README.md`, `CHANGELOG.md`, `docs/architecture.md`, `docs/dependencies.md`, `docs/implementation-plan.md`; new `docs/market-data-sources.md`, `docs/collection-engine.md`, `docs/database-phase-02.md`, and this report.
- **Rust backend:** `src-tauri/Cargo.toml`, `src-tauri/Cargo.lock`, `src-tauri/src/app.rs`, `commands.rs`, `config.rs`, `db.rs`, `db_tests.rs`, `error.rs`, `lib.rs`; new `src-tauri/src/bin/thoth-service.rs`, `src-tauri/src/collection/`, and `src-tauri/src/sources/`.
- **Database:** new `src-tauri/migrations/0002_market_collection.sql`; `.gitattributes` pins migration SQL to LF.
- **Frontend:** `src/app/App.tsx`, `src/app/App.test.tsx`; new `src/features/collection/CollectionPage.tsx`, `CollectionSettings.tsx`, and `src/lib/marketTypes.ts`.

The Phase 02 feature branch is ready for user testing. No Phase 03 work has started.
