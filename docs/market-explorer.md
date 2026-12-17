# Market Explorer

Market Explorer is a local catalogue over `current_market_prices`; search and filtering do not call external APIs. The React page invokes `search_market_explorer` and `get_market_item_detail`. Rust owns input validation, SQL, conversion, and analytics. The interface retains search/filter/page state while moving to Analytics or Valuation and returning to the Explorer.

## Search and filters

Search matches partial item names and base types with case-insensitive SQLite `LIKE`. `%`, `_`, and backslash in the user term are escaped so they remain literal search characters. Optional filters include league, enabled stash category, exact reference currency, original-value bounds, minimum listing count, and observation freshness. Value bounds are disabled until one reference currency is selected; values in different denominations are never compared together.

Freshness is calculated from the saved item observation timestamp: available means within 24 hours, stale means older than 24 hours, and unavailable means the timestamp cannot be parsed or is in the future. Supported sorting is item name, valuation, listing count, and observation recency. Rust maps the sort allowlist to fixed SQL expressions and always adds item ID as a stable tie-breaker.

## Pagination

The default page size is 50 and the backend clamps it to 1–100. Page numbers are bounded; the backend returns the current page, effective page size, total matches, total pages, and available reference currencies. Count and row selection use the same filters. The UI retains filters when moving between pages and displays an empty state when there are no matches.

## Item detail

The detail panel identifies the item and league, displays its original valuation and reference currency, and optionally shows a current conversion from the existing `ConversionService`. Exchange rate and observation metadata remain visible with the original value. Historical prices and conversions come from the existing `AnalyticsService` and conversion service, are bounded to the latest 1,000 records, and retain each actual observation timestamp and listing count. Missing conversion data leaves the original value intact; missing market points are not interpolated.
