# Overview dashboard

The Overview page summarizes saved market data for the selected league. It uses the typed Tauri commands `get_dashboard_summary`, `get_dashboard_activity`, `get_market_movers`, and `get_dashboard_currency_summary`. The Rust `DashboardService` reads existing current-value, snapshot, source-health, league, category, and collection-job tables. The dashboard makes no market requests and does not persist derived rankings.

## Summary cards

- **Market coverage** counts distinct current stash items with valid, finite, non-negative primary values, enabled stash categories containing values, and the latest actual item observation.
- **Currency rates** counts valid collected exchange ratios and categories. Its timestamp comes from the exchange observation itself.
- **Historical observations** counts price snapshots, currency snapshots, and distinct items with price history for the selected league.
- **Data freshness** uses the latest actual market observation. Collection check time and resource retrieval time do not make an old observation fresh. Status is available, stale, unavailable, or insufficient observations.

## Activity

The Recharts stacked daily chart supports seven and thirty days. Each bar groups price and currency snapshots by source observation timestamp. The values count observations saved by THOTH; they do not estimate market trades or combine currencies into an index. The backend bounds the period to 30 days and fills missing calendar days with zero counts.

## Market movers

Seven- and thirty-day lists compare a current item observation with the latest saved observation at or before the comparison cutoff. A mover requires a positive baseline, a finite current value, matching item identity, and the same reference currency. Items without a valid baseline are omitted. Each list is capped at five results and shows original value/currency, percent and absolute changes, available listing count, and observation time.

## Currency and collection status

The currency table starts from current valid collected exchange rates and joins the existing currency analytics result for historical movement. It retains the original reference currency, exchange observation time, and supplied volume. The collection panel shows source health and the latest job, including retrieved/stored counts and failure details, with navigation to Collection.
