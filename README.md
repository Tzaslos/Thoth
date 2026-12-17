# THOTH

Local-first market intelligence for Path of Exile 2. The approved architecture makes THOTH responsible for market collection, storage, validation, and analysis; AI clients consume that capability through MCP.

## Project status

Phase 00 documentation is prepared for user review. Phase 01 implementation has not started: the implementation specification requires Phase 00 approval first.

## Documentation

- [Architecture](docs/architecture.md)
- [Repository structure](docs/repository-structure.md)
- [Dependencies and decisions](docs/dependencies.md)
- [Implementation plan](docs/implementation-plan.md)
- [Change log](CHANGELOG.md)

## Technology and operating constraints

The approved stack is Tauri 2, TypeScript, Rust, SQLite, TailwindCSS, Lucide, Recharts, npm, JSON, Rust HTTP, and MCP. Do not add Docker, Linux-only requirements, a cloud dependency, an alternative JavaScript package manager, public network exposure by default, or automatic bidirectional database synchronization.

The service must operate without an AI client and, once collection data is present, the desktop experience must remain useful offline. The two intended deployments are a MinisForum central service and an independent gaming PC installation, with standalone, central, and hybrid client modes.

## Phase 00 environment observation

At documentation preparation, the repository root contained no existing project files or reusable code. Rust 1.94.1, Cargo 1.94.1, Node.js 24.14.0, and npm 11.19.1 were available. The Tauri CLI check did not return during the initial inspection window; verify the CLI and Windows WebView2/build prerequisites as part of Phase 01 setup. These are machine observations, not project version pins.

## Review gate

Review the Phase 00 documents before starting Phase 01. Any architecture change should be recorded in `CHANGELOG.md` with its requirement, proposed change, and reason.
