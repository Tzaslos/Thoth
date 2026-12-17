ALTER TABLE current_market_prices
    ADD COLUMN collection_job_id INTEGER REFERENCES collection_jobs(job_id);

UPDATE current_market_prices
SET collection_job_id = (
    SELECT snapshot.collection_job_id
    FROM market_price_snapshots snapshot
    WHERE snapshot.item_id = current_market_prices.item_id
      AND snapshot.league_id = current_market_prices.league_id
      AND snapshot.source_id = current_market_prices.source_id
      AND snapshot.source_observed_at = CAST(strftime('%s', current_market_prices.observed_at) AS INTEGER)
    ORDER BY snapshot.snapshot_id DESC
    LIMIT 1
)
WHERE collection_job_id IS NULL;

UPDATE current_market_prices
SET reference_currency = COALESCE(
    reference_currency,
    (
        SELECT snapshot.reference_currency
        FROM market_price_snapshots snapshot
        WHERE snapshot.item_id = current_market_prices.item_id
          AND snapshot.league_id = current_market_prices.league_id
          AND snapshot.source_id = current_market_prices.source_id
          AND snapshot.collection_job_id = current_market_prices.collection_job_id
        ORDER BY snapshot.source_observed_at DESC, snapshot.snapshot_id DESC
        LIMIT 1
    )
)
WHERE reference_currency IS NULL;

CREATE INDEX idx_currency_snapshots_league_job_time
    ON currency_rate_snapshots(league_id, source_id, collection_job_id, source_observed_at DESC);

INSERT INTO app_settings (key, value) VALUES ('preferred_display_currency', '')
ON CONFLICT(key) DO NOTHING;
