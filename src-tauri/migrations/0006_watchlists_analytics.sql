CREATE TABLE watchlists (
    watchlist_id TEXT PRIMARY KEY NOT NULL,
    name TEXT NOT NULL CHECK(length(trim(name)) BETWEEN 1 AND 120),
    description TEXT,
    preferred_currency_id TEXT,
    notes TEXT,
    created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now')),
    updated_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now')),
    archived_at TEXT,
    deleted_at TEXT
);
CREATE INDEX idx_watchlists_active ON watchlists(deleted_at, archived_at, name);

CREATE TABLE watchlist_entries (
    entry_id TEXT PRIMARY KEY NOT NULL,
    watchlist_id TEXT NOT NULL REFERENCES watchlists(watchlist_id),
    item_id TEXT NOT NULL REFERENCES market_items(item_id),
    league_id TEXT NOT NULL REFERENCES leagues(league_id),
    category_id TEXT NOT NULL REFERENCES market_categories(category_id),
    notes TEXT,
    target_price REAL CHECK(target_price IS NULL OR target_price >= 0),
    target_currency_id TEXT,
    target_percentage REAL CHECK(target_percentage IS NULL OR target_percentage >= 0),
    added_at INTEGER NOT NULL DEFAULT (unixepoch()),
    removed_at INTEGER,
    enabled INTEGER NOT NULL DEFAULT 1 CHECK(enabled IN (0,1)),
    UNIQUE(watchlist_id,item_id,league_id,category_id,added_at)
);
CREATE UNIQUE INDEX idx_watchlist_entries_active_identity
    ON watchlist_entries(watchlist_id,item_id,league_id,category_id) WHERE removed_at IS NULL;
CREATE INDEX idx_watchlist_entries_watchlist ON watchlist_entries(watchlist_id,removed_at,enabled);
CREATE INDEX idx_watchlist_entries_item ON watchlist_entries(item_id,league_id,category_id,removed_at);

CREATE TABLE watchlist_alert_rules (
    rule_id TEXT PRIMARY KEY NOT NULL,
    entry_id TEXT NOT NULL REFERENCES watchlist_entries(entry_id),
    rule_type TEXT NOT NULL CHECK(rule_type IN ('priceAbove','priceBelow','percentageIncrease','percentageDecrease','targetReached')),
    threshold_value REAL NOT NULL CHECK(threshold_value >= 0),
    threshold_currency_id TEXT,
    comparison_window_days INTEGER,
    enabled INTEGER NOT NULL DEFAULT 1 CHECK(enabled IN (0,1)),
    created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now')),
    updated_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now')),
    last_evaluated_at INTEGER,
    last_triggered_at INTEGER,
    previous_trigger_state INTEGER
);
CREATE INDEX idx_watchlist_rules_entry ON watchlist_alert_rules(entry_id,enabled);

CREATE TABLE watchlist_alert_events (
    event_id TEXT PRIMARY KEY NOT NULL,
    rule_id TEXT,
    entry_id TEXT,
    watchlist_id TEXT,
    item_id TEXT NOT NULL,
    league_id TEXT NOT NULL,
    category_id TEXT NOT NULL,
    source_observed_at INTEGER NOT NULL,
    original_value REAL NOT NULL,
    reference_currency TEXT,
    converted_value REAL,
    display_currency_id TEXT,
    threshold_value REAL NOT NULL,
    event_rule_type TEXT NOT NULL,
    percentage_change REAL,
    previous_value REAL,
    triggered_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now')),
    acknowledged_at TEXT,
    UNIQUE(rule_id,source_observed_at)
);
CREATE INDEX idx_watchlist_events_unacked ON watchlist_alert_events(acknowledged_at,triggered_at DESC);
CREATE INDEX idx_watchlist_events_watchlist ON watchlist_alert_events(watchlist_id,triggered_at DESC);

CREATE TABLE watchlist_audit (
    audit_id INTEGER PRIMARY KEY AUTOINCREMENT,
    client_id TEXT,
    transport TEXT NOT NULL,
    operation TEXT NOT NULL,
    watchlist_id TEXT,
    entry_id TEXT,
    item_id TEXT,
    league_id TEXT,
    category_id TEXT,
    recorded_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now')),
    result TEXT NOT NULL CHECK(result IN ('success','failure','validation_failure')),
    details TEXT
);
CREATE INDEX idx_watchlist_audit_time ON watchlist_audit(recorded_at DESC);
CREATE INDEX idx_watchlist_audit_watchlist ON watchlist_audit(watchlist_id,recorded_at DESC);
