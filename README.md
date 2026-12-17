# THOTH

Local-first market intelligence for Path of Exile 2. THOTH owns market collection, storage, validation, analysis, and currency conversion. Compatible clients can read local data through the standalone MCP server.

## Project status

Phase 04 adds a standalone read-only MCP server over stdio or loopback Streamable HTTP, plus current and historical valuation conversion. The minimum Rust version is 1.88.0.

## Prerequisites

- Windows 10 or 11 with Microsoft Edge WebView2 Runtime.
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

SQLx applies embedded, ordered SQL files in `src-tauri/migrations/` on startup and tracks completed migrations in `_sqlx_migrations`. Initialization is safe to repeat. Migration 0001 creates `app_settings`; migration 0002 adds source, league, category, current valuation, exchange-rate, collection-job, log, and HTTP-cache tables without changing existing settings. Database files and SQLite journals are excluded by `.gitignore`.

## Market collection

The desktop Settings page controls poe.ninja, automatic collection, interval, concurrency, timeout/retries, leagues, categories, and historical retention. The Collection page can trigger a manual run and inspect recent jobs/source health. Analytics displays separate stash valuations and currency-rate history from saved local snapshots; it makes no extra market requests. See [market data sources](docs/market-data-sources.md), [collection engine](docs/collection-engine.md), [Phase 02 database](docs/database-phase-02.md), [historical data](docs/historical-data.md), [analytics methods](docs/analytics-methodology.md), and [retention policy](docs/retention-policy.md).

For collection without the desktop window, build the service binary with `cargo build --release --manifest-path src-tauri/Cargo.toml --bin thoth-service`, then launch `src-tauri/target/release/thoth-service.exe`. Run one complete configured cycle with `--once`; run a controlled endpoint check with `--live-check`. The service shares the database selected by `THOTH_DATABASE_PATH`, or the same per-user app-data database as the desktop on Windows. Do not run desktop and service against different database paths if they should share collection state.

For AI clients, build `thoth-mcp` with `cargo build --release --manifest-path src-tauri/Cargo.toml --bin thoth-mcp`. Run `src-tauri/target/release/thoth-mcp.exe --stdio` for a client-managed process, or `--http` for a local endpoint at `http://127.0.0.1:13306/mcp` (port override: `THOTH_MCP_PORT`). MCP tools are read-only and use saved local data. See [MCP server](docs/mcp-server.md) and [client setup](docs/mcp-client-setup.md).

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
- [Change log](CHANGELOG.md)
