# Analytics methodology

All calculations run in Rust over stored snapshots. Analytics does not issue external market requests. The database reads are capped at 10,000 rows; charts show at most 1,000 points.

- **Latest and previous:** Most recent and immediately preceding valid observation in source-time order. Absolute movement is latest minus previous. Percentage movement is `(latest - previous) / previous * 100`; it is unavailable when there is no baseline or the baseline is zero.
- **Seven- and thirty-day movement:** Compare the latest observation with the latest available observation at or before the corresponding elapsed-time cutoff. A missing baseline is reported as insufficient observations.
- **Averages:** 24-hour, 7-day, 30-day, and configurable means are arithmetic averages over observations in the elapsed window. They are observation-sample means, not time-weighted estimates. Chart overlays are trailing observation-sample averages.
- **Volatility:** Sample standard deviation of successive natural-log returns `ln(current / prior)` within the trailing 30-day observation window. Requires at least three positive observations (two returns). It is not annualized.
- **Currencies:** Movement and volatility use the exchange-rate field. Primary, volume, and maximum-volume values are exposed independently and are not substituted for the rate.
- **Quality:** Missing valid source values are `unavailableSourceData`; data older than 24 hours is `stale`; fewer than two observations otherwise is `insufficientObservations`. Window-specific missing baselines are separately marked insufficient.

Observation timestamps are original successful source fetch times. Cache check time is not treated as a new market observation.
