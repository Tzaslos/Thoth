# Proposed repository structure

This began as a Phase 01 proposal and now records the implemented paths through Phase 11.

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
│   │   ├── appearance/             # persisted appearance controls and live preview
│   │   ├── dashboard/
│   │   ├── market-explorer/
│   │   ├── analytics/
│   │   ├── watchlists/
│   │   ├── assistant/             # shared dedicated/floating assistant and audio conversion
│   │   ├── collection/
│   │   ├── mcp/
│   │   ├── permissions/
│   │   └── settings/
│   ├── lib/                       # typed Tauri command client, formatting and theme engine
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
│       ├── assistant/              # Lemonade, bounded orchestration and conversations
│       ├── voice/                  # ElevenLabs/Kokoro providers
│       └── diagnostics/
├── tests/                         # TypeScript and cross-boundary integration tests
└── docs/                          # architecture and phase records
```

### Boundary rules

- Rust domain types do not depend on the frontend or a provider's wire-format structs.
- Source adapters do not issue SQL directly; they return validated domain observations to the collection service.
- Database access is centralized behind Rust repositories/services; migrations are the only schema evolution mechanism.
- MCP tools call the same application services used by Tauri commands, not duplicate business logic.
- The desktop entry point is not the only runtime entry point. Service, stdio and HTTP modes share the backend library and do not couple collection lifecycle to a window.
- Secrets remain in OS-appropriate local secret storage or protected local configuration; they are not committed, returned by MCP, or exported by default.
- npm owns JS dependency resolution and scripts. Rust dependencies use Cargo. No pnpm or Yarn files.

## Implemented Phase 01–11 structure

The Phase 01 foundation remains in place. Later modules cover collection, analytics, MCP, conversion, dashboard, Market Explorer, typed item metadata, watchlists and alerts, assistant/voice, remote inference hosting, and appearance customization. Item metadata lives in `src-tauri/src/market_explorer/attributes.rs` and `market_items.metadata_json`; the shared inspector is `src/features/market-explorer/ModifierInspector.tsx`. Migration 0007 is `src-tauri/migrations/0007_assistant_voice.sql`; migrations 0009 and 0010 remain ordered in `src-tauri/migrations/`. The assistant backend is under `src-tauri/src/assistant/`, voice providers under `src-tauri/src/voice/`, remote gateway under `src-tauri/src/remote_host/`, and UI under `src/features/assistant/`. See the relevant phase completion reports.
