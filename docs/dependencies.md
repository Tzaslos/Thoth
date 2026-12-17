# Dependency choices

The mandatory stack comes from the supplied specification. This list distinguishes required choices from library selections to make when scaffolding is approved. It intentionally avoids locking unverified current versions in Phase 00.

| Area | Choice | Reason / constraint |
|---|---|---|
| Desktop shell | Tauri 2 | Required; desktop shell and capability boundary. |
| Frontend | TypeScript + React + Vite | React is implied by the specified Recharts UI; Vite is a small, conventional Tauri frontend build path. Confirm against the installed Tauri template during Phase 01. |
| Styling/icons/charts | TailwindCSS, Lucide React, Recharts | Required by specification; use only where needed in the interface. |
| Package manager | npm with committed `package-lock.json` | Required. Scripts cover frontend development, checks, Tauri development/build, and tests. |
| Backend | Rust | Required; domain logic and independently runnable service components. |
| SQLite | SQLx with SQLite and migrations | SQLx is the specified preference and supports typed async database access/migrations. Confirm Windows build compatibility and offline/runtime migration approach in Phase 01. |
| Async runtime | Tokio | Needed for asynchronous HTTP, collection scheduling, and concurrent service work; use one shared runtime strategy. |
| HTTP client | reqwest with Rustls TLS | HTTPS API collection, conditional requests, timeouts, and bounded response handling without platform OpenSSL setup. |
| MCP | Official Rust MCP SDK selected at Phase 04 | Use a maintained SDK that supports stdio and Streamable HTTP. Record exact crate/version and protocol compatibility before implementation; do not hand-roll MCP framing. |
| Serialization | serde + serde_json | Required JSON boundary and Rust serialization conventions. |
| Logging | tracing + tracing-subscriber | Structured diagnostics on stderr for stdio; add rotation/redaction policy before production use. |
| Validation | Rust domain validation; Zod at frontend form boundaries if useful | Backend validation is authoritative. Avoid duplicating complex business validation in TypeScript. |
| Rust tests | built-in Rust test harness | Required by specification. |
| TypeScript tests | Vitest + Testing Library as needed | Small frontend unit/component test stack; keep business calculations in Rust. |
| MCP integration tests | Rust integration tests with in-process clients/transports | Verify schemas, permissions, transport lifecycle, and predictable errors. |

## Selection constraints and pending checks

- Verify stable versions and Windows requirements when Phase 01 is approved; do not assume that installed global tools match project requirements.
- Inspect the selected Tauri template and capabilities before granting frontend access.
- Select and pin the MCP SDK only when Phase 04 approaches; transport support and protocol compatibility must be checked against current SDK documentation then.
- Keep central service operation independent of a desktop window. If Tauri's runtime lifecycle cannot satisfy this as a supported mode, implement a Rust service binary sharing the backend library; document the packaging approach in Phase 08.
- No container runtime, cloud database, provider-specific AI SDK, browser scraping library, or alternate JS package manager is justified by the current scope.
