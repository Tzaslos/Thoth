# Watchlists

THOTH watchlists are local collections of stable market item identifiers. The identity of an entry is its `item_id`, `league_id`, and `category_id` within one watchlist; historical snapshot IDs are never used as membership identities.

## Lifecycle and history

Migration `0006_watchlists_analytics.sql` creates `watchlists`, `watchlist_entries`, alert rule/event tables, and `watchlist_audit`. IDs are UUID strings. Names are required and limited to 120 characters. Archiving preserves read access while blocking new entries and alert rules. Restoring makes the list editable again. Deletion is a soft delete (`deleted_at`), preserving entries, alert events, and audit records. Entry removal sets `removed_at` and disables tracking; it does not delete market snapshots. A partial unique index prevents duplicate active membership but allows a later re-add after removal and permits the same item in separate watchlists.

An entry stores notes, target amount/currency, optional percentage target, and `added_at`/`removed_at` Unix timestamps. A target amount requires a finite, non-negative value and explicit currency. Conversion is based on the existing conversion service; stale or unavailable conversions remain labeled and are excluded from portfolio totals.

The desktop Watchlists page supports create, archive, restore, confirmed soft delete, tracking from Market Explorer, remove, copy, move, notes/target fields in the service, item comparison selection, and alert creation. MCP reads and mutations use the same service/database paths.

## Portfolio coverage

The estimate is an observed market valuation, not owned inventory or a guaranteed sale price. When a display currency is selected, an item contributes only when the Rust conversion service returns an available conversion. Stale and unavailable items are counted separately. If no display currency is selected, fresh original-denomination values can contribute to coverage counts, but the service never aggregates across currencies; the estimated total remains unavailable until a display currency is selected.

Historical membership is calculated from each entry's add/remove timestamps. `historicalMembership` includes an item only while it was tracked; `currentMembership` uses items currently active in the watchlist for the historical price series. Historical conversion uses the existing historical conversion service and matching snapshots/rates; missing conversions are reported as unavailable, and missing observations are not interpolated. The current implementation bounds the requested window to 366 days and each item's query to 500 observations.

See [portfolio valuation](portfolio-valuation.md) and [watchlist analytics](watchlist-analytics.md).
