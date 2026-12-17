# Market query model

Phase 06 uses the current market and immutable snapshot tables already owned by THOTH. It adds no migration or derived dashboard storage.

## Search query

`MarketExplorerService::search` validates the league, enabled stash category, denomination, finite non-negative valuation bounds, listing minimum, freshness state, sort key/direction, page, and page size before building parameterized SQL. User values are bound parameters. Dynamic SQL is limited to fixed predicates and an allowlisted sort expression; user text never becomes a SQL identifier. Count and selected-page queries join `current_market_prices`, `market_items`, and `market_categories`, constrain league/category enablement and stash type, and apply identical filters.

Search uses `idx_current_prices_league_category` for league/category selection; the regression test checks `EXPLAIN QUERY PLAN` for that index. Results use `LIMIT` and `OFFSET`, page size is capped at 100, and item ID is the stable tie-breaker. Query bounds apply only with an exact reference-currency filter.

## Dashboard reads

Dashboard summary queries aggregate league-scoped current item coverage, valid currency ratios, history counts, source health, and latest collection job. Activity groups immutable snapshot observation times into a bounded 7/30-day calendar. Movers read current values alongside historical snapshots, match item/category/source/reference denomination, require a usable baseline before the cutoff, and calculate movement from actual observations. Currency summary starts from valid current exchange-rate rows and delegates historical statistics to `AnalyticsService`.

## Item detail reads

Current valuation and historical conversions delegate to `ConversionService`. Price movement, averages, volatility, and quality delegate to `AnalyticsService`. Raw price history is bounded to 1,000 snapshots; conversion results are joined only for this one item and bounded result set. Original denominations and missing exchange-rate states are preserved.
