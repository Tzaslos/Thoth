# Proposed repository structure

This began as a Phase 01 proposal and now records the implemented paths through Phase 06.

```text
thoth/
├── README.md
├── CHANGELOG.md
├── package.json                 # npm scripts and frontend/tooling dependencies
├── package-lock.json            # generated and committed with npm
├── index.html
├── tsconfig.json
├── vite.config.ts
├── tailwind.config.ts
├── postcss.config.js
├── src/                          # TypeScript React desktop UI
│   ├── app/
│   ├── components/
│   ├── features/
│   │   ├── dashboard/
│   │   ├── market-explorer/
│   │   ├── analytics/
│   │   ├── watchlists/
│   │   ├── collection/
│   │   ├── mcp/
│   │   ├── permissions/
│   │   └── settings/
│   ├── lib/                       # typed Tauri command client and formatting
│   └── styles/
├── src-tauri/
│   ├── Cargo.toml
│   ├── tauri.conf.json
│   ├── capabilities/
│   ├── migrations/               # ordered SQLite migrations
│   └── src/
│       ├── main.rs               # desktop entry only
│       ├── lib.rs                # shared application wiring
│       ├── commands/             # narrow Tauri UI boundary
│       ├── config/
│       ├── db/
│       ├── domain/               # stable types and validation
│       ├── sources/              # source traits and poe.ninja adapter
│       ├── collection/           # scheduler, jobs and status
│       ├── analytics/
│       ├── dashboard/           # typed league dashboard queries
│       ├── market_explorer/     # validated current-market queries and detail
│       ├── conversion/           # dynamic currency discovery and conversion
│       ├── mcp.rs                # MCP tools, resources and transports
│       ├── bin/thoth-mcp.rs      # standalone MCP process entrypoint
│       ├── permissions/
│       └── diagnostics/
├── tests/                         # TypeScript and cross-boundary integration tests
└── docs/                          # architecture and phase records
```

### Boundary rules

- Rust domain types do not depend on the frontend or a provider's wire-format structs.
- Source adapters do not issue SQL directly; they return validated domain observations to the collection service.
- Database access is centralized behind Rust repositories/services; migrations are the only schema evolution mechanism.
- MCP tools call the same application services used by Tauri commands, not duplicate business logic.
- The desktop entry point is not the only runtime entry point. Phase 08 must add independently launchable service/stdio/HTTP modes using the same library wiring, without coupling collection lifecycle to a window.
- Secrets remain in OS-appropriate local secret storage or protected local configuration; they are not committed, returned by MCP, or exported by default.
- npm owns JS dependency resolution and scripts. Rust dependencies use Cargo. No pnpm or Yarn files.

## Phase 01 files now present

The Phase 01 foundation paths remain in place. Later phase modules now include source collection, analytics, MCP, conversion, dashboard, and market browsing. Phase 04 adds `src-tauri/src/mcp.rs`, `src-tauri/src/conversion/`, `src-tauri/src/bin/thoth-mcp.rs`, the migration 0004 SQL file, and `src/features/valuation/`. Phase 06 adds `src-tauri/src/dashboard/`, `src-tauri/src/market_explorer/`, `src/features/dashboard/`, and `src/features/market-explorer/`; it reuses the existing schema. Watchlists, alerting, and deployment beyond local operation remain later work.
