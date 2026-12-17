CREATE TABLE market_price_snapshots (
    snapshot_id INTEGER PRIMARY KEY AUTOINCREMENT,
    item_id TEXT NOT NULL REFERENCES market_items(item_id),
    league_id TEXT NOT NULL REFERENCES leagues(league_id),
    source_id TEXT NOT NULL REFERENCES data_sources(source_id),
    category_id TEXT NOT NULL REFERENCES market_categories(category_id),
    primary_value REAL NOT NULL CHECK (primary_value >= 0),
    reference_currency TEXT,
    listing_count INTEGER CHECK (listing_count IS NULL OR listing_count >= 0),
    source_observed_at INTEGER NOT NULL CHECK (source_observed_at >= 0),
    collection_job_id INTEGER NOT NULL REFERENCES collection_jobs(job_id),
    snapshot_created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
    UNIQUE (item_id, league_id, source_id, source_observed_at)
);
CREATE INDEX idx_price_snapshots_item_league_time
    ON market_price_snapshots(item_id, league_id, source_observed_at DESC);
CREATE INDEX idx_price_snapshots_category_league_time
    ON market_price_snapshots(category_id, league_id, source_observed_at DESC);
CREATE INDEX idx_price_snapshots_source_time
    ON market_price_snapshots(source_id, source_observed_at DESC);
CREATE INDEX idx_price_snapshots_observation_time
    ON market_price_snapshots(source_observed_at DESC);
CREATE TRIGGER prevent_price_snapshot_update
BEFORE UPDATE ON market_price_snapshots
BEGIN
    SELECT RAISE(ABORT, 'historical price snapshots are immutable');
END;

CREATE TABLE currency_rate_snapshots (
    snapshot_id INTEGER PRIMARY KEY AUTOINCREMENT,
    currency_id TEXT NOT NULL,
    currency_name TEXT NOT NULL,
    item_id TEXT NOT NULL REFERENCES market_items(item_id),
    league_id TEXT NOT NULL REFERENCES leagues(league_id),
    source_id TEXT NOT NULL REFERENCES data_sources(source_id),
    category_id TEXT NOT NULL REFERENCES market_categories(category_id),
    reference_currency TEXT NOT NULL,
    secondary_reference_currency TEXT,
    exchange_rate REAL CHECK (exchange_rate IS NULL OR exchange_rate >= 0),
    primary_value REAL NOT NULL CHECK (primary_value >= 0),
    volume_primary_value REAL CHECK (volume_primary_value IS NULL OR volume_primary_value >= 0),
    max_volume_currency TEXT,
    max_volume_rate REAL CHECK (max_volume_rate IS NULL OR max_volume_rate >= 0),
    source_observed_at INTEGER NOT NULL CHECK (source_observed_at >= 0),
    collection_job_id INTEGER NOT NULL REFERENCES collection_jobs(job_id),
    snapshot_created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
    UNIQUE (currency_id, league_id, source_id, category_id, source_observed_at)
);
CREATE INDEX idx_currency_snapshots_currency_league_time
    ON currency_rate_snapshots(currency_id, league_id, source_observed_at DESC);
CREATE INDEX idx_currency_snapshots_category_league_time
    ON currency_rate_snapshots(category_id, league_id, source_observed_at DESC);
CREATE INDEX idx_currency_snapshots_source_time
    ON currency_rate_snapshots(source_id, source_observed_at DESC);
CREATE INDEX idx_currency_snapshots_observation_time
    ON currency_rate_snapshots(source_observed_at DESC);
CREATE TRIGGER prevent_currency_snapshot_update
BEFORE UPDATE ON currency_rate_snapshots
BEGIN
    SELECT RAISE(ABORT, 'historical currency snapshots are immutable');
END;

INSERT INTO app_settings (key, value) VALUES
    ('history_retention_unit', 'unlimited'),
    ('history_retention_amount', '90')
ON CONFLICT(key) DO NOTHING;

-- Phase 02 rewrote current observed_at during cache reads. Where the original
-- cached response is still available, restore its actual first-fetch timestamp.
UPDATE current_market_prices
SET observed_at = (
    SELECT strftime('%Y-%m-%dT%H:%M:%fZ', cache.fetched_at, 'unixepoch')
    FROM market_categories category
    JOIN http_response_cache cache
      ON cache.cache_key = 'poe_ninja:stash:' || current_market_prices.league_id || ':' || category.api_category
    WHERE category.category_id = current_market_prices.category_id
)
WHERE EXISTS (
    SELECT 1
    FROM market_categories category
    JOIN http_response_cache cache
      ON cache.cache_key = 'poe_ninja:stash:' || current_market_prices.league_id || ':' || category.api_category
    WHERE category.category_id = current_market_prices.category_id
);

UPDATE currency_rates
SET observed_at = (
    SELECT strftime('%Y-%m-%dT%H:%M:%fZ', cache.fetched_at, 'unixepoch')
    FROM market_categories category
    JOIN http_response_cache cache
      ON cache.cache_key = 'poe_ninja:exchange:' || currency_rates.league_id || ':' || category.api_category
    WHERE category.category_id = currency_rates.category_id
)
WHERE EXISTS (
    SELECT 1
    FROM market_categories category
    JOIN http_response_cache cache
      ON cache.cache_key = 'poe_ninja:exchange:' || currency_rates.league_id || ':' || category.api_category
    WHERE category.category_id = currency_rates.category_id
);
