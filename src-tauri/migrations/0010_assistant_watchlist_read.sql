CREATE TABLE assistant_permissions_new (
    identity_id TEXT NOT NULL REFERENCES assistant_client_identity(identity_id) ON DELETE CASCADE,
    permission TEXT NOT NULL CHECK (permission IN (
        'market.read',
        'market.history.read',
        'market.analytics.read',
        'sources.read',
        'collection.status.read',
        'watchlist.read'
    )),
    allowed INTEGER NOT NULL CHECK (allowed IN (0,1)),
    updated_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now')),
    PRIMARY KEY(identity_id,permission)
);

INSERT INTO assistant_permissions_new(identity_id,permission,allowed,updated_at)
SELECT identity_id,permission,allowed,updated_at FROM assistant_permissions;

DROP TABLE assistant_permissions;
ALTER TABLE assistant_permissions_new RENAME TO assistant_permissions;

INSERT INTO assistant_permissions(identity_id,permission,allowed)
VALUES('thoth-desktop-assistant','watchlist.read',1);
