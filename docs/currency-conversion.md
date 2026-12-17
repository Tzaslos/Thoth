# Currency conversion

Conversion is implemented in Rust and shared by Tauri commands and MCP tools. It uses currencies observed in the local poe.ninja PoE 2 exchange data; the UI contains no maintained currency list. Original market valuations are preserved and returned beside converted values.

## Rate direction and formula

The poe.ninja API reference says `core.primary` is the currency in which line values are quoted and `core.rates` maps currency IDs to their rate against that primary currency. THOTH stores each map entry directly as target units per primary unit and calculates:

```text
converted target amount = original primary amount × target units per primary unit
```

The primary currency uses identity rate 1. For example, 10 Divine × 28.68 Chaos per Divine = 286.8 Chaos. No inversion is applied. The current [poe.ninja API reference](https://poe.ninja/docs/api) documents `core.primary`, `core.rates`, and `primaryValue`.

Only finite, strictly positive rates are usable. Missing or invalid rates produce an unavailable quality status. Rates older than 24 hours are stale for current conversion. An overflowed/non-finite computed result is withheld.

## Reference and historical matching

Stash valuations are denominated in the primary currency from exchange metadata. Migration 0004 attaches current price rows to the collection job and backfills the reference currency from exchange data collected for that league/job where possible. It also repairs historical price-snapshot reference currencies from their matching job. When an exact job match is unavailable, current resolution uses the latest reliable league/source currency metadata.

Historical conversion first chooses an exchange snapshot from the same collection job. Otherwise it uses the latest preceding observation for the same league and source, only when it is within 24 hours of the valuation. Future observations are never eligible. Results include the chosen observation time and matching method. If a reference or compatible rate cannot be established, the original valuation remains available and the converted amount is absent.

## Local data check

On 17 December 2026, a read-only inspection of the existing local database found collected rates for Chaos Orb and Exalted Orb against Divine Orb at the same observation (`2026-12-17T13:53:19Z`): 25.34 Chaos and 213.2 Exalted per Divine. The local database was not modified during this check. These values are a point-in-time example, not current market guidance; MCP/UI results always include the saved observation time and freshness status.

Known source limitation: if the source response or older database records do not contain enough exchange metadata to identify the primary currency, THOTH reports reference currency unavailable rather than assuming Divine.
