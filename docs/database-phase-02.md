# Phase 02 database

Migration `0002_market_collection.sql` extends the Phase 01 SQLite database and leaves `app_settings` rows intact. SQLx runs it on startup. A migration test constructs a Phase 01-only database, adds custom settings, opens it through the current migrator, and verifies both retention and new tables.

`.gitattributes` keeps migration SQL in LF form on Windows because SQLx validates applied migration checksums against file bytes. This preserves existing database checksums across Windows checkouts.

New structures:

- `data_sources`: source enablement, base URL, health and attempt/success timestamps.
- `leagues`: stable IDs, names, discovery timestamps and current availability.
- `market_categories`: API type, exchange/stash distinction, enablement.
- `market_items`: source-normalized item identity and optional metadata.
- `current_market_prices`: upserted stash item valuation and listing count by league/source.
- `currency_rates`: exchange ratio, primary valuation, volume and max-volume fields by league/category/source.
- `collection_jobs` and `collection_logs`: run status, counters, failures and category diagnostics.
- `http_response_cache`: response bodies, validators and expiry metadata for conditional requests.

Foreign keys and lookup indexes are defined in the migration. Every category's market item and valuation/rate write is transactional. Migration 0003 adds append-only price and currency snapshot tables without replacing the current tables; details are in [historical data](historical-data.md). It also corrects Phase 02 current observation timestamps from retained cache fetch times where possible.

SQLite uses foreign keys, WAL, and a five-second busy timeout. Database files and journals remain local and are excluded from version control.
