# THOTH

Local-first market intelligence for Path of Exile 2. THOTH owns market collection, storage, validation, and analysis; AI clients will consume those capabilities through MCP in later phases.

## Project status

Phase 01 establishes the Windows desktop shell, local Rust backend, SQLite settings store, and migration path. Market collection, analytics, and MCP are not implemented yet.

## Prerequisites

- Windows 10 or 11 with Microsoft Edge WebView2 Runtime.
- Visual Studio 2022 Build Tools or Community with the **Desktop development with C++** workload and Windows 10/11 SDK.
- Rust stable `x86_64-pc-windows-msvc` toolchain (`rustup`/`cargo`).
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

SQLx applies embedded, ordered SQL files in `src-tauri/migrations/` on startup and tracks completed migrations in `_sqlx_migrations`. Initialization is safe to repeat. The initial migration creates `app_settings` and seeds `deployment_mode=standalone` and `log_level=info`. Database files and SQLite journals are excluded by `.gitignore`.

## Checks

```powershell
npm ci
npm run build
npm test
cargo test --manifest-path src-tauri/Cargo.toml
```

The frontend and Rust suites check navigation, local settings initialization/persistence, migration repeatability, and controlled database errors. Rust/Tauri commands on Windows should run in a Visual Studio 2022 Developer Command Prompt (or after calling its `VsDevCmd.bat`) so the MSVC compiler and linker are on `PATH`. `npm run tauri:dev` is the interactive desktop launch command. Initial launch remains local and does not require internet access once the application has been built.

## Project documents

- [Architecture](docs/architecture.md)
- [Repository structure](docs/repository-structure.md)
- [Dependencies and implementation decisions](docs/dependencies.md)
- [Implementation plan](docs/implementation-plan.md)
- [Change log](CHANGELOG.md)
