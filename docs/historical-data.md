# Historical data

Migration `0003_historical_analytics.sql` adds append-only price and currency observation tables. Current price and currency tables from Phase 02 remain in place for fast latest-value reads.

`market_price_snapshots` stores stash valuations, optional reference currency/listing count, item/league/source/category identity, source observation time, collection job, and local creation time. `currency_rate_snapshots` stores exchange rate, primary valuation, volume valuation, and maximum-volume rate in separate columns. Uniqueness constraints prevent a source observation from being inserted twice; update triggers reject edits to history.

Every new successful HTTP 200 response may record a snapshot even when its values match the prior observation. Cache reuse and HTTP 304 retain the original fetch time and do not append history. Current values and snapshots are written in the same category transaction. Historical query commands support item/currency, league, category, time-range, limit, and offset filters, capped at 10,000 records per request.

Phase 02 retained only current rows and response cache; migration 0003 does not fabricate earlier snapshots. It uses cached fetch timestamps to repair current observation timestamps when a matching response remains available. Rows without surviving cache evidence retain their existing time.
