# Price alerts

Alert rules are attached to a watchlist entry and support `priceAbove`, `priceBelow`, `percentageIncrease`, `percentageDecrease`, and `targetReached`. Price thresholds require a finite, non-negative threshold and an explicit currency. Percentage rules require a 1–365 day comparison window.

## Evaluation and deduplication

The existing collection service invokes alert evaluation only after a fresh HTTP 200 response has been persisted; cached and not-modified payloads do not evaluate alerts. Evaluation ignores invalid values and observations older than 24 hours or more than five minutes in the future. It runs after the collection transaction so an alert failure is logged without rolling back collected prices.

For price thresholds, the evaluator stores the previous predicate state and fires only on false-to-true crossings. A repeated source observation cannot create repeated events: `watchlist_alert_events` has a unique `(rule_id, source_observed_at)` constraint. Price thresholds are compared in the rule's explicit currency. Cross-denomination rules use `ConversionService`; stale or unavailable rates suppress the trigger. Percentage changes use a valid historical baseline from the configured window in the same original denomination. A qualifying first percentage comparison may fire; subsequent alerts require the predicate to cross back and become true again.

Alert events copy item, league, category, original valuation, reference currency, converted value when available, selected currency, threshold, rule type, comparison value/movement, and source observation timestamp. Rule deletion preserves events and their copied rule type. Acknowledgement timestamps and unacknowledged status are retained. No external notification provider is used.

## Permissions and audit

MCP rule changes and acknowledgements require `watchlist.write`; alert reads require `watchlist.read`. The desktop and MCP call the same Rust service. Mutations are recorded in `watchlist_audit` with client ID when applicable, transport, operation, related IDs, result, and validation/error details. See [MCP tool contracts](mcp-tools.md).
