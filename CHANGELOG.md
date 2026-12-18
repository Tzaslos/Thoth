# Change log

## Phase 11 — Themes and appearance customization

- Added an early-starting CSS token theme engine with Dark, Light and System modes, eight dual-mode presets, custom six-digit HEX colors, saved appearance settings, density, radius and a persisted collapsible sidebar.
- Added live preview, preset reset, reset-all, accessible controls and contrast-aware text/accent derivation. Rust validates persisted appearance values.
- Replaced application component color literals with semantic theme tokens and moved Recharts axes, series, grids and tooltips to dynamic chart tokens.
- Phase 09 remote AI hosting remains provisional pending compatibility and multi-machine release acceptance.

## Phase 10 — Item intelligence and modifier inspector

- Reused the existing poe.ninja `market_items.metadata_json` record through a bounded typed Rust attributes model; partial collection payloads merge into prior metadata so omitted optional fields do not erase known attributes.
- Extended Market Explorer detail and local lazy hover inspection, added expandable Watchlist attribute rows, and exposed `get_market_item_attributes` through Tauri and MCP under the existing `market.read` permission.
- Added metadata provenance, timestamp/freshness, honest unavailable states, structured modifier display and public-source versus individual trade listing caveats.
- Added a local assistant lookup across active watchlists and saved leagues so item detail questions use the entry's exact league and category rather than guessing from the selected league.
- Verification and known limits are recorded in [Phase 10 completion report](docs/phase-10-completion-report.md).

## 2026-12-18 — Phase 09 remote AI hosting (in progress)

- Added the standalone `thoth-host` binary and loopback-only authenticated inference gateway with chat streaming, model discovery, Whisper and Kokoro routes, host-side downloaded-model allowlisting, hashed per-client credentials, rotation/revocation, and bounded chat/speech concurrency lanes.
- Added opt-in Remote THOTH AI Host settings, HTTPS validation, Windows Credential Manager credential storage, remote model discovery/chat/transcription/Kokoro routing, and client-side local tool execution.
- Added Tailscale Serve/private-host setup, client registration, security, privacy and troubleshooting documentation. No Tailscale configuration is changed automatically; Funnel is not used.
- Automated checks and remaining live Tailscale/multi-client acceptance are recorded in [Phase 09 completion report](docs/phase-09-completion-report.md).

## 2026-12-18 — Phase 08 assistant and voice integration

- Added a loopback-only Lemonade client, model discovery and manual tool-calling probe, streaming chat, cancellation, bounded read-tool orchestration, local conversations and migration 0007.
- Added a desktop-only assistant identity authorized by the existing permission service for five read permission groups; market refresh, arbitrary URL access and code execution are not exposed.
- Added a dedicated Assistant page and shared floating panel, structured tool result cards, conversation export/delete, explicit push-to-talk WAV conversion and Whisper submission.
- Added Kokoro local speech and consent-gated ElevenLabs streaming TTS behind a Rust provider interface. Secrets stay in Windows Credential Manager; conversation audio retention defaults off.
- Lemonade 11.6.0 was inspected before implementation. Qwen3-Coder-30B-A3B-Instruct-GGUF passed a real structured tool-call probe; Gemma 4 returned a device-removed error locally. Whisper and Kokoro endpoints worked. ElevenLabs was not tested because no key/consent was supplied.
- Verification status and environment caveats are in [Phase 08 completion report](docs/phase-08-completion-report.md).

## 2026-12-17 — Phase 07 watchlists and analytics

- Added migration 0006 for watchlists, stable item membership with history, denomination-aware targets, price alert rules/events, and audit rows.
- Added shared Rust watchlist/alert services, current and historical portfolio valuation, crossing-trigger alert evaluation in the existing collection lifecycle, and MCP watchlist/alert/comparison/category tools with scoped permissions.
- Replaced the Watchlists placeholder with a desktop list, tracked-item table, portfolio history, comparison, transfer, deletion confirmation, and alert centre. Added a Market Explorer tracking action.
- Category-level median and movement rankings remain deferred pending validated methodology and coverage implementation; the category MCP tool reports count and freshness coverage.
- Verification: pending final Windows and frontend run. See `docs/phase-07-completion-report.md`.

## 2026-12-17 — Phase 06 dashboard and market explorer

- Added a league-aware Overview dashboard for saved coverage, freshness, 7/30-day snapshot activity, same-denomination historical movers, collected currency summaries, and collection/source health.
- Added local SQLite Market Explorer search, filters, safe sorting, bounded pagination, original and converted valuations, and historical item detail using existing analytics/conversion services.
- Added six typed Tauri commands and no database migration. The existing league/category index is used by the Explorer query.
- Fixed initial item detail selection when the Explorer category filter is set to all.
- Verification: 9 frontend tests passed; production build passed; Rust all-target suite passed serially (51 unit and 2 integration tests); all-target check and isolated-target release build passed. See the Phase 06 completion report.

## 2026-12-17 — Phase 05 permissions, security and MCP management

- Added migration 0005 for registered clients, client permissions, credential hashes, source grants, network approvals and security audit.
- Added shared Rust authorization for MCP tools and resources, registered stdio identity, and individual bearer authentication for loopback Streamable HTTP.
- Added one-time HTTP credentials stored in Windows Credential Manager with rotation and revocation.
- Added Disabled, Ask and Approved sources policies and the `request_market_refresh` MCP tool. Refresh requests validate supported IDs and use the existing collector.
- Restricted poe.ninja to fixed HTTPS paths, no redirects, public resolved addresses pinned for each request, bounded timeouts and response size.
- Added MCP Management and Permissions and Network Access desktop sections, including approval actions and audit retention.
- Scheduled collection remains independent of the AI network policy.

## 2026-12-17 — MCP resource observation timestamps

- Requirement: Distinguish resource retrieval time from the underlying market observation, keep last successful collection separate, and avoid reporting empty or configuration-only data as fresh market data.
- Change: MCP resources now return `retrievedAt`, actual `observationTimestamp`, `lastSuccessfulCollection`, and a quality status derived only from the underlying market observation. Market overview uses saved current/snapshot timestamps; resources without market observations report unavailable source data.
- Verification: Added stale-observation, empty-dataset, configuration-resource, and empty MCP market-overview regressions. Rust all-target tests passed (42 total).

## 2026-12-17 — Tauri JavaScript/Rust version alignment

- Requirement: Resolve the Tauri version warning while keeping the Rust 2.11 line, Phase 04 functionality, and npm as the package manager.
- Change: Constrained `@tauri-apps/api` to `~2.11.1` and `@tauri-apps/cli` to `~2.11.5`; regenerated the npm lockfile. Rust remains on Tauri 2.11.6 and rmcp remains pinned to 3.15.0.
- Verification: `npm ci`, six frontend tests, production build, 39 Rust tests, and `npm run tauri dev` passed. The desktop window opened and the dev output contained no Tauri version mismatch warning.

## 2026-12-17 — Phase 04 MCP server and currency conversion

- Requirement: Provide a standalone read-only MCP server over stdio and Streamable HTTP, local market discovery/pricing tools and resources, and current/historical currency conversion shared with the desktop Valuation page.
- Change: Added standalone `thoth-mcp`, 13 required market tools and six read-only resources, validated structured results, loopback-only HTTP transport, migration 0004 collection-job linkage and local currency preference, dynamic currency discovery, current and historical conversion, and the Valuation interface. Pinned `rmcp` 3.15.0 and raised the project MSRV to Rust 1.88.0 in the preceding separate commit.
- Reason: Allow compatible local MCP hosts and the desktop UI to consume the same saved market data and Rust calculations without introducing AI-triggered collection or network fetches.
- Verification: 38 Rust tests passed, including stdio/HTTP transport integration; 6 frontend tests passed; Rust 1.88 all-target check and Windows release build passed; frontend build passed. Details and limitations are in [Phase 04 completion report](docs/phase-04-completion-report.md).
- Limits: HTTP remains loopback-only and has no authentication or client permission management. Snapshot history starts with Phase 03; unsupported conversion pairs and missing rates remain unavailable.

## 2026-12-17 — Phase 03 historical pricing and analytics

- Requirement: Preserve Phase 01/02 records while adding immutable market and currency snapshots, timestamp-correct caching, historical analytics, bounded history queries, and explicit retention.
- Change: Added migration 0003, transactionally writes source-time snapshots with current values, restores Phase 02 cached observation timestamps when response-cache entries survive, and prevents cache/304 reads from advancing current valuations or duplicating snapshots. Added Rust movement, 7/30 day baselines, rolling observation-sample averages, sample standard deviation of successive log returns, freshness/quality status, and bounded historical query commands. Added an Analytics view with separate stash and currency modes, source observation chart and average overlay, plus retention policy/preview/confirmed cleanup controls.
- Reason: Make previously collected market values useful over time without additional market requests and preserve the difference between exchange ratios and stash valuations.
- Verification: Rust tests and TypeScript/Vite build recorded in the Phase 03 completion report. Database upgrade test checks a Phase 02 current value and repairs its cached timestamp without creating backfilled history.
- Limits: Snapshot history begins with new HTTP 200 observations after migration; old Phase 02 history cannot be reconstructed. If an old cache entry has already expired or been evicted, migration cannot repair that row's observation time.

Changes to approved requirements and architecture are recorded here with the original requirement, proposed change, and reason. Routine implementation details do not need an entry.

## 2026-12-17 — Phase 02 market collection

- Requirement: Add a documented PoE2 public-market source, cache-aware HTTP adapter, collection jobs, current valuations, source health, scheduler, independent service entrypoint, and typed UI commands without implementing historical analytics or MCP.
- Change: Added a Rust poe.ninja adapter for league, exchange, and stash endpoints; validates normalized observations; adds Rustls HTTPS with approved-host validation, response limits, conditional caching and bounded retries; adds migration 0002 for source/category/league/current-value/rate/job/log/cache data; and adds a shared collection engine and `thoth-service` binary. Settings now control source, categories, leagues, schedule, concurrency, timeout, retries and optional contact. The UI includes collection settings and a compact operational status/manual-run page.
- Reason: Implement the user-approved Phase 02 scope on `feature/phase-02-market-collection` while keeping request execution and persistence in Rust.
- Architecture deviations: No historical snapshot table was added; no TypeScript network client, MCP, or Phase 03 analytics were added. Category support is seeded from the documented endpoint types because the API has no category discovery endpoint.
- Verification: 22 Rust tests passed; 3 frontend tests passed; `npm ci` completed with zero reported vulnerabilities; TypeScript/Vite production build passed; Rust all-target check and optimized release build passed. The controlled live check on 2026-12-17 returned league `Conquerors of Wraeclast`, HTTP 200 and 53 Currency lines/rates, and HTTP 200 and 178 UniqueWeapons items. A temporary database was removed after the check.
- Runtime note: request timeout, retry limit, and User-Agent contact are used when the source client starts; restart the process to apply changes to those values. Schedule and selection settings are reloaded by the collector.

## 2026-12-17 — Windows desktop startup fixes

- Requirement: Start the Tauri desktop reliably with the additional `thoth-service` Cargo binary and preserve existing Phase 01 database migrations on Windows.
- Change: Set `default-run = "thoth"`, cancel collection through managed state from Tauri's run callback, pin migration SQL to LF with `.gitattributes`, and retain migration causes in startup errors.
- Reason: Resolve Cargo binary ambiguity, avoid accessing Tauri state before `setup` manages it, and prevent CRLF checkout conversion from changing SQLx migration checksums.
- Verification: `npm run tauri dev` reached `target/debug/thoth.exe` without a startup panic. The existing database reports both migrations successful with 10 settings and 24 categories. All 22 Rust tests pass.

## 2026-12-17 — Phase 00 baseline

- Requirement: Establish project documentation and architecture before implementation.
- Change: Added the Phase 00 architecture, repository structure, dependency rationale, and gated implementation plan based on the supplied Technical Implementation Specification v1.0.
- Reason: The repository was empty and the specification requires review and approval of Phase 00 before Phase 01 begins.
- Architecture deviations: None proposed.

## 2026-12-17 — Phase 01 application foundation

- Requirement: Establish a Tauri 2, TypeScript/React, Rust, SQLite/SQLx application that initializes offline and provides a restricted desktop shell.
- Change: Added npm/Vite/Tailwind frontend, Tauri 2 configuration and core-only capability, shared Rust library, typed app/settings commands, tracing diagnostics, SQLx SQLite pool, embedded initial settings migration, and frontend/Rust tests. Preserved the Phase 00 architecture and added the actual implementation record to its documents.
- Reason: Implement the user-approved Phase 01 scope on `feature/phase-01-foundation`.
- Architecture deviations: None. Configuration is currently represented by local database settings and startup defaults; no credentials or network configuration were added.
- Verification: `npm ci` completed. Frontend production build passed. Frontend navigation test initially exposed an assertion made after leaving the Overview page; moved the database assertion before navigation and reran. Rust test/build and desktop launch results are recorded after completion.
- Dependency review: npm initially reported three Vitest advisories (one moderate, two critical). Upgraded Vitest to 5.1.2; `npm audit` then reported zero vulnerabilities.
- Configuration: Added `THOTH_DATABASE_PATH` as an optional machine-specific override; default remains the per-user Tauri app-data path.
