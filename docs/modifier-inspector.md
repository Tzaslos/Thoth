# Modifier Inspector

`ModifierInspector` is shared by Market Explorer hover/detail and expanded Watchlist entries.

- Compact mode shows identity, base type, variant, corruption, properties, and available implicit/explicit groups.
- Full mode organizes implicit, explicit, granted skill, property, requirement, and utility groups in that order. Empty groups are omitted; source modifier text is rendered verbatim. Structured values stay visible when represented as primitive data.
- Missing or invalid source metadata is labelled unavailable. Metadata provenance and observation time are shown where present, along with the warning that source metadata is not a specific trade listing's random rolls.
- Market Explorer loads attributes lazily on pointer hover or keyboard focus, caches responses for the current session and ignores stale request completions for the current hover. Clicking a result selects its existing full detail view.
- Watchlist rows keep their existing compact table until expanded. Inspector content does not participate in valuation or alert calculations.

The optional item icon is not rendered. If added later, only HTTPS URLs on the poe.ninja or poecdn host allowlist should be used, with a failure fallback; metadata is never interpreted as HTML.
