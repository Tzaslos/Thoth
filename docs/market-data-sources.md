# Market data sources

Phase 02 supports the public [poe.ninja API](https://poe.ninja/docs/api) for Path of Exile 2. The adapter is fixed to `https://poe.ninja/poe2/api/economy`; URLs and hosts are not user supplied. Rust performs all external requests.

## Endpoints

- `GET /leagues` returns league `id` and `name`. Results are stored locally. An empty response does not deactivate the last known leagues.
- `GET /exchange/current/overview?league={league}&type={type}` returns `core.primary`, `core.secondary`, `core.rates`, `core.items`, and `lines`. Primary valuations, exchange ratios, and volume fields are stored distinctly; exchange observations are not presented as stash listing prices.
- `GET /stash/current/item/overview?league={league}&type={type}` returns current item valuations and listing counts. Optional variant, category, corruption, level, modifier, icon, and related metadata is preserved as JSON where supplied.

## Categories

Exchange: Currency, Fragments, Abyss, UncutGems, LineageSupportGems, Essences, SoulCores, Idols, Runes, Ritual, Expedition, Delirium, Breach, Verisium, Forgemarks.

Stash: UniqueWeapons, UniqueArmours, UniqueAccessories, UniqueFlasks, UniqueCharms, UniqueJewels, UniqueSanctumRelics, UniqueTablets, PrecursorTablets.

The endpoint does not supply a distinct category discovery feed; these supported API identifiers are seeded in migration 0002 and can be enabled or disabled in Settings. League discovery is dynamic.

## HTTP behavior

Requests use Rustls HTTPS and a descriptive ASCII `THOTH/0.1` User-Agent. Optional `user_agent_contact` or `THOTH_CONTACT` adds a caller-supplied contact value; no personal address is hard-coded. The client has a configurable request timeout, 4 MiB response limit, no redirects, and exact `poe.ninja` host validation.

ETag and Last-Modified validators are stored with response bodies in the local SQLite cache and sent conditionally after expiry. A 304 reuses the prior validated body. Cache-Control max-age and Expires are respected; the fallback TTL is five minutes. no-store responses are not retained. Transient transport/timeouts, HTTP 429, and 5xx responses use bounded exponential backoff, honor Retry-After up to 30 seconds, and stop at the configured attempt limit. 404 category responses are recorded as unavailable without marking the source unhealthy.

The documented approximate five-minute HTTP caching and hourly PoE2 refresh inform the one-hour default collection interval. They are separate intervals: the HTTP cache can satisfy subsequent requests without another source request.

## Normalization and limitations

Source DTOs stay private to the Rust adapter. Required identifiers and valuation fields are validated; optional fields tolerate omission and unknown future API fields. Exchange item names fall back to the source identifier when metadata omits a name. Stash items use itemId, then detailsId, then a line identifier as a stable-key fallback. League responses expose id/name but no active flag, so returned entries are treated as currently available. API availability and category coverage can vary by league; unavailable categories remain visible in logs. poe.ninja describes the API as an incidental public surface with no stability guarantee or SLA, so fields and routes may change; the tolerant adapter, cache, and logged failures are intended to keep such changes controlled.

This phase stores current values only. It does not retain price history, calculate trends, or query undocumented/private endpoints.

## Controlled live check (2026-12-17)

`thoth-service --live-check` used one temporary database and one live request per endpoint (the league response is cached for the following category lookups). The returned current league was `Conquerors of Wraeclast`. League discovery succeeded; exchange Currency returned HTTP 200 with 53 normalized lines/rates; stash UniqueWeapons returned HTTP 200 with 178 normalized items. The first observed currency ID was `alch`, and the first stash item was `Runeseeker's Call`. The temporary database was removed after the check. Counts and availability can change with the live API.

A fixture-based normalized exchange example keeps the valuation and exchange ratio distinct:

```json
{
  "currencyId": "chaos",
  "currencyName": "Chaos Orb",
  "referenceCurrency": "divine",
  "exchangeRate": 28.68,
  "primaryValue": 0.0349,
  "volumePrimaryValue": 189.4,
  "maxVolumeCurrency": "divine",
  "maxVolumeRate": 0.0349
}
```
