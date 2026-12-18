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

## Phase 01 files now present

The Phase 01 foundation paths remain in place. Later phase modules include collection, analytics, MCP, conversion, dashboard, Market Explorer and typed item metadata, watchlists/alert analytics, and the assistant/voice layer. Item metadata lives in `src-tauri/src/market_explorer/attributes.rs` and `market_items.metadata_json`; the shared inspector is `src/features/market-explorer/ModifierInspector.tsx`. See the [Phase 10 completion report](phase-10-completion-report.md).

The Phase 01 foundation paths remain in place. Later phase modules include collection, analytics, MCP, conversion, dashboard, Market Explorer, watchlists/alert analytics, and the assistant/voice layer. Migration 0007 is `src-tauri/migrations/0007_assistant_voice.sql`; assistant backend is `src-tauri/src/assistant/`, voice providers are under `src-tauri/src/voice/`, and shared desktop UI is `src/features/assistant/`. See the [Phase 08 completion report](phase-08-completion-report.md).
# Phase 09 additions

- `src-tauri/src/remote_host/`: standalone gateway service, host registry, credential authentication, model allowlist, request validation and gateway tests.
- `src-tauri/src/bin/thoth-host.rs`: local host operator CLI and standalone server entry point.
- `docs/remote-ai-*.md`, `docs/tailscale-setup.md`, `docs/client-registration.md`: host/client topology, operating and security guidance.
