# Watchlist and advanced analytics

THOTH performs all analytics calculations in Rust. Current item trends reuse `AnalyticsService`; currency conversions reuse `ConversionService`. Item comparisons are limited to ten items and report original denomination, selected-currency conversion quality, 7/30-day movement, volatility, listings, observation count, and data quality. A missing conversion stays unavailable; a multi-series comparison should only be charted after the series have a common valid denomination.

The analytics methodology for item volatility remains the documented sample standard deviation of successive log returns; no prediction model is used. Percentage alert baselines use source snapshots in a bounded one-day window around the configured look-back point and must match the item's reference currency.

Category analytics never sums heterogeneous asking prices or describes listing counts as transaction volume. The MCP category endpoint reports collected item counts, items with snapshots, valid current valuations, median current valuation only when one reference denomination is present, and average percentage movement/highest and lowest movers only where items have at least two observations and a same-denomination baseline in the 7-to-8-day look-back window. The endpoint scans at most 20,000 recent category snapshots; this cap is returned with the analytics data.

Watchlist historical values use exact saved observation timestamps and historical exchange observations. The two membership modes are `historicalMembership` and `currentMembership`; absent observations are not interpolated. Every returned point includes valued and unavailable item counts and the selected display currency.
