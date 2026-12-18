# Item metadata

## Source and storage

THOTH uses item metadata normalized by its existing poe.ninja public market adapter and stored in `market_items.metadata_json`. The inspector reads this local field; lookup does not scrape pages, access a game account or private stash, call an undocumented endpoint, or trigger collection. Metadata is item/category source data, not the individual randomized rolls on a particular trade listing.

Supported fields include variant, source category, corruption, level requirement, implicit and explicit modifiers, granted skills, property/requirement/utility modifier groups, flavour text and a trusted source icon URL. Modifier values remain JSON so object, numeric, range, and future fields survive; text is exposed without rewriting it. Unknown fields inside modifier objects are retained.

## Availability, bounds, and freshness

Missing JSON is reported as unavailable. A valid empty object means metadata was collected but supplied no recognized fields. Missing modifier groups remain absent, and explicit empty groups remain empty. Malformed, non-object, and payloads over 256 KiB are reported with an `invalid_*` metadata status while item identity and valuation remain usable. Text is capped at 4,000 characters and modifier groups at 100 entries; nested JSON collections are bounded. Metadata is rendered as text, never executable HTML.

The source identifier is `poe_ninja`; timestamps use the source observation time saved when metadata is written. Freshness is `available`, `stale` (older than 24 hours), or `unavailable` when no usable timestamp exists.

## Refresh policy

The existing collector remains authoritative. Incoming metadata objects merge their supplied top-level keys with previously stored keys. Omitted optional keys do not erase older values; a collection with no metadata leaves existing metadata and its observation time untouched. A later supplied value replaces that key. No new column, table, collector, or collection trigger is introduced.

## AI access

`get_item_attributes` accepts an item, league, and category and returns only metadata already collected locally. It uses the existing `market.read` permission. It reports unavailable metadata rather than inventing values. An assistant can first call `search_market_items`, then use the returned item ID with this tool. For comparisons, distinguish source-provided fields from absent fields and label any interpretation; do not infer market value impact without market evidence.

Example question: “Search for Dawn Edge in Standard and list its source-provided explicit modifiers. Which requested values are missing?”

Known limits: poe.ninja coverage varies by category and item; metadata does not guarantee the affixes on any individual trade listing. Icon presentation is deferred; returned icon URLs are restricted to HTTPS poe.ninja/poecdn hosts.
