CREATE TABLE data_sources (
    source_id TEXT PRIMARY KEY NOT NULL,
    name TEXT NOT NULL,
    base_url TEXT NOT NULL CHECK (base_url LIKE 'https://%'),
    enabled INTEGER NOT NULL DEFAULT 1 CHECK (enabled IN (0, 1)),
    last_successful_collection TEXT,
    last_attempted_collection TEXT,
    health_status TEXT NOT NULL DEFAULT 'unknown'
        CHECK (health_status IN ('unknown', 'healthy', 'degraded', 'unavailable')),
    health_message TEXT
);

CREATE TABLE leagues (
    league_id TEXT PRIMARY KEY NOT NULL,
    name TEXT NOT NULL,
    first_discovered_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
    last_discovered_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
    active INTEGER NOT NULL DEFAULT 1 CHECK (active IN (0, 1))
);
CREATE INDEX idx_leagues_active_name ON leagues(active, name);

CREATE TABLE market_categories (
    category_id TEXT PRIMARY KEY NOT NULL,
    display_name TEXT NOT NULL,
    api_category TEXT NOT NULL UNIQUE,
    collection_type TEXT NOT NULL CHECK (collection_type IN ('exchange', 'stash')),
    enabled INTEGER NOT NULL DEFAULT 1 CHECK (enabled IN (0, 1))
);

CREATE TABLE market_items (
    item_id TEXT PRIMARY KEY NOT NULL,
    item_name TEXT NOT NULL,
    base_type TEXT,
    category_id TEXT NOT NULL REFERENCES market_categories(category_id),
    details_id TEXT,
    metadata_json TEXT,
    updated_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))
);
CREATE INDEX idx_market_items_category_name ON market_items(category_id, item_name);

CREATE TABLE current_market_prices (
    item_id TEXT NOT NULL REFERENCES market_items(item_id),
    league_id TEXT NOT NULL REFERENCES leagues(league_id),
    source_id TEXT NOT NULL REFERENCES data_sources(source_id),
    category_id TEXT NOT NULL REFERENCES market_categories(category_id),
    primary_value REAL NOT NULL CHECK (primary_value >= 0),
    reference_currency TEXT,
    listing_count INTEGER CHECK (listing_count IS NULL OR listing_count >= 0),
    observed_at TEXT NOT NULL,
    PRIMARY KEY (item_id, league_id, source_id)
);
CREATE INDEX idx_current_prices_league_category ON current_market_prices(league_id, category_id);
CREATE INDEX idx_current_prices_observed ON current_market_prices(observed_at);

CREATE TABLE currency_rates (
    item_id TEXT NOT NULL REFERENCES market_items(item_id),
    league_id TEXT NOT NULL REFERENCES leagues(league_id),
    source_id TEXT NOT NULL REFERENCES data_sources(source_id),
    category_id TEXT NOT NULL REFERENCES market_categories(category_id),
    currency_id TEXT NOT NULL,
    currency_name TEXT NOT NULL,
    reference_currency TEXT NOT NULL,
    secondary_reference_currency TEXT,
    exchange_rate REAL CHECK (exchange_rate IS NULL OR exchange_rate >= 0),
    primary_value REAL NOT NULL CHECK (primary_value >= 0),
    volume_primary_value REAL CHECK (volume_primary_value IS NULL OR volume_primary_value >= 0),
    max_volume_currency TEXT,
    max_volume_rate REAL CHECK (max_volume_rate IS NULL OR max_volume_rate >= 0),
    observed_at TEXT NOT NULL,
    PRIMARY KEY (currency_id, league_id, source_id, category_id)
);
CREATE INDEX idx_currency_rates_league ON currency_rates(league_id, observed_at);

CREATE TABLE collection_jobs (
    job_id INTEGER PRIMARY KEY AUTOINCREMENT,
    source_id TEXT NOT NULL REFERENCES data_sources(source_id),
    league_id TEXT REFERENCES leagues(league_id),
    started_at TEXT NOT NULL,
    completed_at TEXT,
    status TEXT NOT NULL CHECK (status IN ('running', 'completed', 'partial', 'failed', 'cancelled')),
    records_retrieved INTEGER NOT NULL DEFAULT 0 CHECK (records_retrieved >= 0),
    records_stored INTEGER NOT NULL DEFAULT 0 CHECK (records_stored >= 0),
    failure_information TEXT
);
CREATE INDEX idx_collection_jobs_started ON collection_jobs(started_at DESC);
CREATE INDEX idx_collection_jobs_league_status ON collection_jobs(league_id, status);
CREATE UNIQUE INDEX idx_one_running_job_per_league
    ON collection_jobs(source_id, league_id) WHERE status = 'running' AND league_id IS NOT NULL;

CREATE TABLE collection_logs (
    log_id INTEGER PRIMARY KEY AUTOINCREMENT,
    logged_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
    job_id INTEGER REFERENCES collection_jobs(job_id) ON DELETE SET NULL,
    league_id TEXT REFERENCES leagues(league_id),
    category_id TEXT REFERENCES market_categories(category_id),
    event_type TEXT NOT NULL,
    status TEXT NOT NULL,
    diagnostic_message TEXT
);
CREATE INDEX idx_collection_logs_job_time ON collection_logs(job_id, logged_at);
CREATE INDEX idx_collection_logs_league_category ON collection_logs(league_id, category_id, logged_at);

-- Bodies are kept locally so a 304 response can safely reuse the last valid payload.
CREATE TABLE http_response_cache (
    cache_key TEXT PRIMARY KEY NOT NULL,
    response_body TEXT NOT NULL,
    etag TEXT,
    last_modified TEXT,
    cache_control TEXT,
    expires_at INTEGER NOT NULL,
    fetched_at INTEGER NOT NULL,
    last_checked_at INTEGER NOT NULL
);

INSERT INTO data_sources (source_id, name, base_url)
VALUES ('poe_ninja', 'poe.ninja public economy API', 'https://poe.ninja/poe2/api/economy')
ON CONFLICT(source_id) DO NOTHING;

INSERT INTO market_categories (category_id, display_name, api_category, collection_type) VALUES
    ('currency', 'Currency', 'Currency', 'exchange'),
    ('fragments', 'Fragments', 'Fragments', 'exchange'),
    ('abyss', 'Abyssal Bones', 'Abyss', 'exchange'),
    ('uncut_gems', 'Uncut Gems', 'UncutGems', 'exchange'),
    ('lineage_support_gems', 'Lineage Gems', 'LineageSupportGems', 'exchange'),
    ('essences', 'Essences', 'Essences', 'exchange'),
    ('soul_cores', 'Soul Cores', 'SoulCores', 'exchange'),
    ('idols', 'Idols', 'Idols', 'exchange'),
    ('runes', 'Runes', 'Runes', 'exchange'),
    ('ritual', 'Omens', 'Ritual', 'exchange'),
    ('expedition', 'Expedition', 'Expedition', 'exchange'),
    ('delirium', 'Liquid Emotions', 'Delirium', 'exchange'),
    ('breach', 'Catalysts', 'Breach', 'exchange'),
    ('verisium', 'Verisium', 'Verisium', 'exchange'),
    ('forgemarks', 'Forgemarks & Bloodmarks', 'Forgemarks', 'exchange'),
    ('unique_weapons', 'Unique Weapons', 'UniqueWeapons', 'stash'),
    ('unique_armours', 'Unique Armours', 'UniqueArmours', 'stash'),
    ('unique_accessories', 'Unique Accessories', 'UniqueAccessories', 'stash'),
    ('unique_flasks', 'Unique Flasks', 'UniqueFlasks', 'stash'),
    ('unique_charms', 'Unique Charms', 'UniqueCharms', 'stash'),
    ('unique_jewels', 'Unique Jewels', 'UniqueJewels', 'stash'),
    ('unique_sanctum_relics', 'Unique Relics', 'UniqueSanctumRelics', 'stash'),
    ('unique_tablets', 'Unique Tablets', 'UniqueTablets', 'stash'),
    ('precursor_tablets', 'Precursor Tablets', 'PrecursorTablets', 'stash')
ON CONFLICT(category_id) DO NOTHING;

INSERT INTO app_settings (key, value) VALUES
    ('source_poe_ninja_enabled', 'true'),
    ('selected_leagues', '[]'),
    ('collection_interval_minutes', '60'),
    ('automatic_collection', 'true'),
    ('max_concurrent_requests', '2'),
    ('request_timeout_seconds', '20'),
    ('retry_max_attempts', '3'),
    ('user_agent_contact', '')
ON CONFLICT(key) DO NOTHING;
