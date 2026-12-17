CREATE TABLE mcp_clients (
    client_id TEXT PRIMARY KEY NOT NULL CHECK (length(client_id) BETWEEN 1 AND 120),
    display_name TEXT NOT NULL CHECK (length(display_name) BETWEEN 1 AND 160),
    client_type TEXT NOT NULL CHECK (client_type IN ('stdio', 'http')),
    enabled INTEGER NOT NULL DEFAULT 1 CHECK (enabled IN (0, 1)),
    registered_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
    last_connected_at TEXT
);

CREATE TABLE mcp_client_permissions (
    client_id TEXT NOT NULL REFERENCES mcp_clients(client_id) ON DELETE CASCADE,
    permission TEXT NOT NULL CHECK (permission IN (
        'market.read', 'market.history.read', 'market.analytics.read',
        'market.refresh', 'sources.read', 'collection.status.read'
    )),
    allowed INTEGER NOT NULL CHECK (allowed IN (0, 1)),
    updated_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
    PRIMARY KEY (client_id, permission)
);

CREATE TABLE client_credentials (
    credential_id TEXT PRIMARY KEY NOT NULL,
    client_id TEXT NOT NULL REFERENCES mcp_clients(client_id) ON DELETE CASCADE,
    token_hash BLOB NOT NULL UNIQUE CHECK (length(token_hash) = 32),
    created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
    expires_at TEXT,
    revoked_at TEXT,
    rotated_from TEXT REFERENCES client_credentials(credential_id)
);

CREATE TABLE network_source_grants (
    client_id TEXT NOT NULL REFERENCES mcp_clients(client_id) ON DELETE CASCADE,
    source_id TEXT NOT NULL CHECK (source_id = 'poe_ninja'),
    operation TEXT NOT NULL CHECK (operation IN ('market_refresh')),
    updated_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
    PRIMARY KEY (client_id, source_id, operation)
);

CREATE TABLE network_approvals (
    approval_id TEXT PRIMARY KEY NOT NULL,
    client_id TEXT NOT NULL REFERENCES mcp_clients(client_id) ON DELETE CASCADE,
    transport TEXT NOT NULL CHECK (transport IN ('stdio', 'http')),
    source_id TEXT NOT NULL CHECK (source_id = 'poe_ninja'),
    operation TEXT NOT NULL CHECK (operation = 'market_refresh'),
    league_id TEXT NOT NULL,
    category_ids_json TEXT NOT NULL,
    status TEXT NOT NULL CHECK (status IN ('pending', 'approved', 'rejected', 'cancelled', 'expired', 'consumed')),
    requested_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
    expires_at TEXT NOT NULL,
    decided_at TEXT,
    consumed_at TEXT
);

CREATE TABLE network_audit (
    audit_id INTEGER PRIMARY KEY AUTOINCREMENT,
    client_id TEXT REFERENCES mcp_clients(client_id) ON DELETE SET NULL,
    transport TEXT NOT NULL CHECK (transport IN ('stdio', 'http', 'desktop', 'system')),
    operation TEXT NOT NULL CHECK (length(operation) BETWEEN 1 AND 120),
    source_id TEXT,
    league_id TEXT,
    category_ids_json TEXT,
    decision TEXT NOT NULL CHECK (decision IN ('allowed', 'denied', 'pending', 'approved', 'rejected', 'completed', 'failed', 'revoked')),
    approval_id TEXT REFERENCES network_approvals(approval_id) ON DELETE SET NULL,
    http_status INTEGER,
    duration_ms INTEGER CHECK (duration_ms IS NULL OR duration_ms >= 0),
    failure_classification TEXT,
    recorded_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))
);

CREATE INDEX idx_mcp_clients_enabled ON mcp_clients(enabled, client_type);
CREATE INDEX idx_client_credentials_lookup ON client_credentials(token_hash, revoked_at, expires_at);
CREATE INDEX idx_client_permissions_client ON mcp_client_permissions(client_id, permission);
CREATE INDEX idx_network_grants_source_operation ON network_source_grants(source_id, operation, client_id);
CREATE INDEX idx_network_approvals_status_expiry ON network_approvals(status, expires_at);
CREATE INDEX idx_network_approvals_client ON network_approvals(client_id, requested_at DESC);
CREATE INDEX idx_network_audit_timestamp ON network_audit(recorded_at DESC);
CREATE INDEX idx_network_audit_source_operation ON network_audit(source_id, operation, recorded_at DESC);

INSERT INTO app_settings (key, value) VALUES
    ('ai_network_mode', 'disabled'),
    ('security_audit_retention_days', '90')
ON CONFLICT(key) DO NOTHING;
