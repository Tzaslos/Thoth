# Portfolio valuation

Watchlist totals estimate the current market value of tracked item records. They do not represent an owned inventory, the quantity owned, or a guaranteed sale price. THOTH preserves each source valuation and its reference currency and uses the existing Rust `ConversionService` for conversion.

Only available, fresh conversions contribute to an estimate in the selected display currency. Stale item observations, stale exchange observations, invalid values, missing reference currencies, and missing rates are excluded and counted as stale or unavailable. The total is `null` when no entry has a valid value; missing data is never silently treated as zero. Watchlists are independent and active-entry uniqueness prevents a duplicate item from contributing twice within one list.

Historical totals use immutable price and currency snapshots through historical conversion matching. No current exchange rate is substituted for a past rate and missing observations are not interpolated. `historicalMembership` includes an entry from `added_at` until `removed_at`; `currentMembership` charts current entries across their available historical prices. Each returned point carries the number of valued and unavailable items, the measurement timestamp, and display currency. Requested measurement ranges are limited to 366 days.

When no display currency is selected, original-denomination valuations can contribute to coverage counts, but THOTH does not aggregate across currencies. The estimated total remains unavailable until an explicit display currency is selected.
