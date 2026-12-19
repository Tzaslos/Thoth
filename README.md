# THOTH

Local-first market intelligence for Path of Exile 2. THOTH owns market collection, storage, validation, analysis, and currency conversion. Compatible clients can read local data through the standalone MCP server.

## Project status

Phase 09 remote AI hosting and Phase 12 release preparation are on `feature/phase-12-release`. The corrected physical test candidate is `v0.1.1-beta.1`; clean install/upgrade and authenticated remote inference acceptance remain pending. Open **AI Settings** directly from the sidebar to choose local or remote mode. Phase 11 adds configurable application themes and appearance settings. The minimum Rust version remains 1.88.0; `rmcp` remains pinned to 3.15.0. See the [Phase 12 completion report](docs/phase-12-completion-report.md) and [release candidate correction](docs/phase-12-release-candidate-correction.md) for test evidence and release gates.

## Prerequisites

- Windows 11 x64 (official initial target); Windows 10 x64 22H2 is conditional on applicable security support/ESU. WebView2 Runtime is required for the desktop UI. See [installation](docs/installation.md) and [Windows compatibility](docs/windows-compatibility.md).
- Visual Studio 2022 Build Tools or Community with the **Desktop development with C++** workload and Windows 10/11 SDK.
- Rust stable `x86_64-pc-windows-msvc` toolchain (`rustup`/`cargo`).
- Rust 1.88.0 or newer (Phase 04 MSRV).
- Node.js and npm (npm is the only JavaScript package manager used).

## Install and run

From the repository root:

```powershell
npm ci
npm run tauri:dev
```

Frontend-only development and production bundle:

```powershell
npm run dev
npm run build
```

Build a desktop release bundle:

```powershell
npm run tauri:build
```

## Local database

By default, application data is stored under Tauri's app data directory for the current user, normally `%APPDATA%\com.thoth.market-intelligence\thoth.sqlite3`. Set the machine-specific `THOTH_DATABASE_PATH` environment variable before launch to use another local path. The path displayed by the app's local workspace card is authoritative for the running installation. THOTH creates the parent directory and database on first launch.

SQLx applies embedded, ordered SQL files in `src-tauri/migrations/` on startup and tracks completed migrations in `_sqlx_migrations`. Initialization is safe to repeat. Migration 0001 creates `app_settings`; migration 0002 adds source, league, category, current valuation, exchange-rate, collection-job, log, and HTTP-cache tables without changing existing settings. Migration 0006 adds local watchlists, historical entry membership, price alerts, and mutation audit. Database files and SQLite journals are excluded by `.gitignore`.

Migration 0007 adds local assistant history, a fixed assistant permission identity, and metadata for optional audio retention. See [watchlists](docs/watchlists.md), [price alerts](docs/price-alerts.md), [watchlist analytics](docs/watchlist-analytics.md), [portfolio valuation](docs/portfolio-valuation.md), [assistant architecture](docs/assistant-architecture.md), and [privacy](docs/assistant-privacy.md).

## Market collection

The desktop Settings page controls poe.ninja, automatic collection, interval, concurrency, timeout/retries, leagues, categories, and historical retention. The Collection page can trigger a manual run and inspect recent jobs/source health. Analytics displays separate stash valuations and currency-rate history from saved local snapshots; it makes no extra market requests. See [market data sources](docs/market-data-sources.md), [collection engine](docs/collection-engine.md), [Phase 02 database](docs/database-phase-02.md), [historical data](docs/historical-data.md), [analytics methods](docs/analytics-methodology.md), and [retention policy](docs/retention-policy.md).

For collection without the desktop window, build the service binary with `cargo build --release --manifest-path src-tauri/Cargo.toml --bin thoth-service`, then launch `src-tauri/target/release/thoth-service.exe`. Run one complete configured cycle with `--once`; run a controlled endpoint check with `--live-check`. The service shares the database selected by `THOTH_DATABASE_PATH`, or the same per-user app-data database as the desktop on Windows. Do not run desktop and service against different database paths if they should share collection state.

For AI clients, build `thoth-mcp` with `cargo build --release --manifest-path src-tauri/Cargo.toml --bin thoth-mcp`. Run `src-tauri/target/release/thoth-mcp.exe --stdio` for a client-managed process, or `--http` for a local endpoint at `http://127.0.0.1:13306/mcp` (port override: `THOTH_MCP_PORT`). Read tools use saved local data. `request_market_refresh` may queue supported collection subject to the desktop network access policy. See [MCP server](docs/mcp-server.md) and [client setup](docs/mcp-client-setup.md).

Phase 05 adds registered clients, per-client MCP permissions, individual HTTP bearer credentials, and AI refresh network policy. Configure these in **MCP Management** and **Permissions and Network Access**. HTTP access remains authenticated and loopback-only; scheduled collection keeps its independent settings. See the [security model](docs/security-model.md), [client permissions](docs/client-permissions.md), [network access policy](docs/network-access-policy.md), and [audit logging](docs/audit-logging.md).

Phase 06 adds a saved-data Overview dashboard and paginated Market Explorer with original/converted valuations, historical item detail, freshness, movers, and collection status. Search is local SQLite work; the dashboard and explorer do not trigger external market requests. See [dashboard](docs/dashboard.md), [Market Explorer](docs/market-explorer.md), and [query model](docs/market-query-model.md).

Phase 08 adds a local Lemonade-powered assistant with a dedicated page and shared floating panel, permission-gated read-only THOTH tools, local conversation history, explicit push-to-talk transcription, and optional ElevenLabs/Kokoro response speech. There is no cloud LLM fallback, wake word, or always-listening capture. See [Lemonade integration](docs/lemonade-integration.md), [voice integration](docs/voice-integration.md), [assistant permissions](docs/assistant-permissions.md), and [client setup](docs/assistant-client-setup.md).

Phase 11 adds persistent Dark, Light, and System modes; eight dual-mode presets; custom accent and per-mode surface colors; density, radius, sidebar controls, contrast-aware color derivation, and chart tokens. See [theme system](docs/theme-system.md), [appearance customization](docs/appearance-customisation.md), and [theme accessibility](docs/theme-accessibility.md).

Phase 09 adds an opt-in standalone `thoth-host.exe` inference gateway. It binds only to loopback, forwards approved inference to local Lemonade, and is intended to be privately exposed through Tailscale Serve HTTPS. Each client retains local application data and executes THOTH tools locally. See [remote AI architecture](docs/remote-ai-architecture.md) and [host setup](docs/remote-ai-host-setup.md). Release validation and multi-machine acceptance remain outstanding.

## Checks

```powershell
npm ci
npm run build
npm test
cargo test --manifest-path src-tauri/Cargo.toml
```

The frontend and Rust suites check navigation, local settings initialization/persistence, migration repeatability, collection normalization, cache behavior, and collection failure handling. Rust/Tauri commands on Windows should run in a Visual Studio 2022 Developer Command Prompt (or after calling its `VsDevCmd.bat`) so the MSVC compiler and linker are on `PATH`. `npm run tauri:dev` is the interactive desktop launch command. Collection requires an internet connection; the app shell and local settings remain available offline.

## Project documents

- [Architecture](docs/architecture.md)
- [Repository structure](docs/repository-structure.md)
- [Dependencies and implementation decisions](docs/dependencies.md)
- [Implementation plan](docs/implementation-plan.md)
- [MCP server](docs/mcp-server.md)
- [MCP tools](docs/mcp-tools.md)
- [Currency conversion](docs/currency-conversion.md)
- [MCP client setup](docs/mcp-client-setup.md)
- [Security model](docs/security-model.md)
- [Client permissions](docs/client-permissions.md)
- [Network access policy](docs/network-access-policy.md)
- [Audit logging](docs/audit-logging.md)
- [Phase 09 completion report](docs/phase-09-completion-report.md)
- [Remote AI architecture](docs/remote-ai-architecture.md)
- [Remote AI host setup](docs/remote-ai-host-setup.md)
- [Tailscale setup](docs/tailscale-setup.md)
- [Client registration](docs/client-registration.md)
- [Remote AI security](docs/remote-ai-security.md)
- [Remote AI troubleshooting](docs/remote-ai-troubleshooting.md)
- [Phase 05 completion report](docs/phase-05-completion-report.md)
- [Phase 06 completion report](docs/phase-06-completion-report.md)
- [Phase 12 completion report](docs/phase-12-completion-report.md)
- [Phase 12 prerelease draft notes](docs/phase-12-prerelease-draft.md)
- [Phase 12 release candidate correction](docs/phase-12-release-candidate-correction.md)
- [Windows installation](docs/installation.md)
- [Windows compatibility](docs/windows-compatibility.md)
- [Upgrading](docs/upgrading.md)
- [Backup and restore](docs/backup-and-restore.md)
- [Troubleshooting](docs/troubleshooting.md)
- [Known limitations](docs/known-limitations.md)
- [Release checklist](docs/release-checklist.md)
- [Dashboard](docs/dashboard.md)
- [Market Explorer](docs/market-explorer.md)
- [Market query model](docs/market-query-model.md)
- [Change log](CHANGELOG.md)
