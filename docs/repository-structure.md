# Proposed repository structure

This is a proposal for Phase 01; no application scaffold is created during Phase 00.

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
│   │   ├── explorer/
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
│       ├── mcp/                  # protocol-neutral service and transports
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

The proposed paths above are now in place for the initial foundation: `src/app/App.tsx`, `src/app/App.test.tsx`, `src/styles.css`, the root Vite/TypeScript/Tailwind configuration, and `src-tauri/` with shared library, Tauri binary, command/config/database/error modules, capability file, and embedded migration. Market, MCP, collection, analytics, watchlist, and permission modules remain deferred.
