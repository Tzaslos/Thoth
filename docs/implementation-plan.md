# Implementation plan and review gates

## Phase 11 — themes and appearance customization

**Implementation record:** Implemented on `feature/phase-11-themes-appearance`. The React theme engine applies persisted CSS tokens before app mount, supports eight light/dark presets, System mode, validated custom colors, contrast derivation, live preview, compact density, central radii and saved sidebar preference. Rust validates appearance setting values. Charts use themed series, grid, axis and tooltip colors. See `docs/phase-11-completion-report.md` for final verification. Phase 12 is authorized on `feature/phase-12-release`; keep it separate from `main` pending user acceptance.

Each phase is delivered on its own feature branch. Do not commit incomplete work to `main`. A phase is ready for user acceptance when its implementation, relevant automated checks, and a concise evidence summary are reviewable. Push and merge follow the user testing/approval gate in the specification.

## Phase 00 — Documentation and architecture (approved)

**Deliverables:** This README, architecture, repository structure, dependency rationale, implementation plan, and change log. Record environment observations and unresolved decisions. No Phase 01 code scaffold in this phase.

**Review gate:** Approved by the user in the Phase 01 execution request.

## Phase 01 — Tauri foundation, Rust backend, SQLite

Create npm-managed Tauri 2 + TypeScript foundation, shared Rust application library, local SQLite initialization, versioned migrations, typed command boundary, basic settings/configuration, and offline startup. Confirm Windows toolchain/build prerequisites and settle migration embedding/SQLx features. Verify desktop launch, schema initialization, repeatable migrations, and offline startup.

**Implementation record:** Delivered on `feature/phase-01-foundation`, then merged to main with approval as recorded in the Phase 02 execution request. The initial settings migration and shell remain intact.

## Phase 02 — Market adapters and collection

Implement documented poe.ninja PoE2 adapter, dynamic league/category discovery, cache-aware HTTPS requests, normalization/validation, configurable collection jobs, source health, bounded retries, and manual/automatic scheduling. Verify supported endpoints, rate/caching behavior, and failure isolation with fixtures and controlled integration checks.

**Implementation record:** Delivered on `feature/phase-02-market-collection`. League discovery is dynamic; the endpoint has no category-discovery feed, so the 15 exchange and 9 stash types listed in the source docs are seeded. Added current prices and rates only, typed Tauri commands, Settings controls, a compact Collection page, and the standalone `thoth-service` process. Verification and live results are recorded in the Phase 02 change log and completion report. Do not begin Phase 03 without user approval.

## Phase 03 — Historical store and analytics

**Implementation record:** Delivered on `feature/phase-03-historical-analytics`. Migration 0003 adds immutable snapshots and retention settings; collection records source timestamps transactionally; Rust calculates movement, rolling averages, and sample log-return volatility; the Analytics view and retention controls use typed Tauri commands. Methodology, historical storage, retention, and verification are documented in the Phase 03 completion report. Backup/restore remains a later implementation item.

## Phase 04 — MCP service, tools, resources

Implement MCP service independently of the UI with stdio and Streamable HTTP, schemas for all 12 initial tools, read-only resources, stable structured results, source/timestamp metadata, validation, and predictable errors. Pin SDK/protocol compatibility and verify desktop-independent stdio lifecycle and HTTP transport behavior.

**Implementation record:** Delivered on `feature/phase-04-mcp-conversion`; the MSRV was raised to 1.88.0 in a separate commit before MCP dependencies were introduced. The standalone `thoth-mcp` provides stdio and loopback Streamable HTTP, the specified read-only tools/resources, and shares the Rust conversion and analytics services with the Valuation UI. Watchlists, remote access, client permissions, and refresh-triggering tools remain deferred. See `docs/phase-04-completion-report.md`.

## Phase 05 — Permissions, security, audit

Implement disabled/ask/approved-source modes, client registration and permission checks, origin validation, authentication for non-loopback listeners, allowlists and DNS/resolved-address protection, limits, credential isolation, and audit logging. Make remote access opt-in. Verify denied/approved paths and ensure clients cannot alter their own permissions.

**Implementation record:** Implemented on `feature/phase-05-permissions-security` with authenticated loopback HTTP, registered stdio identity, a shared Rust permission service, client and source grants, bounded approvals, secure credential lifecycle, audit retention, and the shared-collector refresh tool. The Phase 05 report records verification and limitations. It is not merged to `main`.

## Phase 06 — Desktop dashboard and market explorer

Build the navigation shell, dashboard, explorer/search/filter/detail views, current values, history, source freshness, and collection status. Use typed backend commands and Recharts for initial graphs. Verify empty, stale, unavailable, and populated states.

**Implementation record:** Implemented on `feature/phase-06-dashboard-explorer` after the approved Phase 05 merge. The dashboard uses league-scoped saved observations and job/source state; the Explorer queries current SQLite values with validated filters and bounded pagination. Detail conversion and history reuse existing Rust services. No migration was needed. See the Phase 06 completion report and feature docs for verification and limitations.

## Phase 07 — Watchlists and advanced analytics

Implement named watchlists and entries, MCP watchlist mutation audit, movement/rates/averages/volatility views, category comparisons, and current valuation preservation under retention. Verify UI and MCP use the same services.

## Phase 08 — Assistant and voice integration (approved and merged)

Implemented and merged to main. The approved local-first assistant has read-only tools through the existing permission service, dedicated and floating UI, bounded local conversation storage, explicit push-to-talk transcription, and consent-gated ElevenLabs/Kokoro speech. No cloud LLM fallback, wake word, or always-listening capture.

**Implementation record:** Approved and merged into `main`. See the [Phase 08 completion report](phase-08-completion-report.md).

## Phase 09 — Remote AI hosting and Tailscale connectivity

Implementation reconciled from `feature/phase-09-remote-ai-hosting` onto the Phase 12 main baseline without duplicating migration 0009 or losing migration 0010 and Phase 10/11. The `v0.1.1-beta.1` correction adds a direct AI Settings sidebar route and embedded build identity so the gaming PC can be checked without inspecting source. Gateway/Tailscale connectivity and authorization passed the user's physical tests; authenticated desktop model discovery and inference remain pending. Do not mark this phase fully accepted until the outstanding actual-device tests are complete. See [Phase 09 completion report](phase-09-completion-report.md) and [Phase 12 release candidate correction](phase-12-release-candidate-correction.md).

## Phase 10 — Item intelligence (implemented and merged)

Use existing poe.ninja metadata stored in `market_items.metadata_json` to provide bounded typed item attributes in the Market Explorer, detail view, Watchlists, and the `market.read` MCP tool. Preserve partial metadata across collection updates, report provenance and freshness, and keep source-level metadata distinct from individual listing rolls. See [item metadata](item-metadata.md), [modifier inspector](modifier-inspector.md), and the [Phase 10 completion report](phase-10-completion-report.md).

## Phase 12 — Compatibility, packaging and release

Authorized on `feature/phase-12-release` from main `5622b537eeaa20911bf9dfaf4f1d473dcb57227`. Reconcile Phase 09; verify Windows compatibility, packaging, data migration/backup/restore, security, full regression and multi-machine acceptance; prepare a prerelease without publishing. Keep Rust 1.88.0, rmcp 3.15.0 and npm. Do not merge to main until explicit acceptance. See `docs/phase-12-completion-report.md`.

## Cross-phase requirements

- Use npm scripts and `npm ci`; commit `package.json` and `package-lock.json` together.
- Keep source API peculiarities out of UI/MCP contracts.
- Collection and service operation must not require an AI client or open desktop window.
- Preserve secrets and do not expose credentials through MCP or default exports.
- Record architectural changes with original requirement, proposed change, and reason.
- Exclusions in the specification remain excluded unless separately approved and designed.
# Phase 07 status

Phase 07 adds local watchlists, tracked item membership/history, denomination-aware targets, alert rules/events, current and historical portfolio APIs, item comparison, MCP permissions/audit, and the desktop Watchlists/alert-centre workflow. It was merged into main at `31f819294f0389773929db97f95c5c14492842c9` before Phase 08 began. See [Phase 07 completion report](phase-07-completion-report.md) and [watchlist documentation](watchlists.md).
