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

## Phase 01 resolved choices

The frontend uses React 19, TypeScript 5.9, Vite 7, TailwindCSS 3 with PostCSS, and Lucide React. Tailwind 3 was selected to use the straightforward PostCSS configuration without an additional Vite plugin. Vitest with jsdom and Testing Library checks the navigation shell.

The backend uses SQLx 0.8.6 with bundled SQLite, Tokio/Rustls runtime, macros, and embedded migrations. A Tauri-managed Tokio runtime drives initial database setup. Tauri, its build crate, and npm CLI are on major version 2. Cargo and npm lockfiles are committed to make resolved versions reproducible. The initial Vitest 3 selection had three audit advisories; it was upgraded to Vitest 5.1.2, after which `npm audit` reported zero vulnerabilities.

The database defaults to the Tauri per-user app-data folder and can be overridden with the machine-specific `THOTH_DATABASE_PATH` environment variable. No configuration file containing secrets is introduced.

## Phase 02 resolved choices

The source adapter uses `reqwest` 0.12 with Rustls and Tokio. `async-trait` defines the mockable market source/transport boundaries; `futures-util` bounds category concurrency; `httpdate` parses Expires and Retry-After headers; `tokio-util` supplies cancellation tokens. No browser scraping, API credentials, or JS HTTP dependency is used. SQLite stores cache response bodies alongside validators so HTTP 304 can reuse a previously validated response.

## Phase 04 resolved choices

The minimum supported Rust version is **1.88.0**. This is a project MSRV; contributors may use a newer stable toolchain. The Phase 04 compatibility gate resolved dependencies with Cargo's incompatible-Rust fallback and verified the locked graph, tests, and Windows release binaries under Rust 1.88.0.

The MCP SDK is pinned to `rmcp = "=3.15.0"`, with default features disabled and only `macros`, `schemars`, `server`, `transport-io`, and `transport-streamable-http-server` enabled. The crate reports Rust 1.88 compatibility. `axum` hosts the SDK's Streamable HTTP service on loopback; `time` and `httpdate` cover timestamp/header handling already used by the application. No client, OAuth, prompt, or skills features are selected. `Cargo.lock` records the compatible resolution.

## Phase 05 security dependencies

`keyring` 3.6.3 uses the Windows native credential store for HTTP bearer secrets. `sha2` hashes tokens, `subtle` compares hashes in constant time, `base64` encodes generated credentials, and `uuid` supplies secure client/credential/approval identifiers. The `http` crate exposes authenticated request extensions to RMCP tool handlers. `rmcp = "=3.15.0"` and Rust MSRV 1.88.0 are unchanged.

## Phase 08 assistant and voice

The assistant reuses `reqwest` with Rustls and proxy bypass. `futures-util` streams OpenAI-compatible SSE and provider audio responses; `url` supports strict loopback endpoint parsing. `keyring` stores optional Lemonade and ElevenLabs credentials in Windows Credential Manager. Existing `base64`, `uuid`, `tokio-util`, `serde_json`, SQLx, and Tauri event APIs handle audio payloads, cancellation, history, and streaming events. No cloud LLM SDK, browser HTTP client, microphone SDK, or package-manager change was added. Tauri CSP allows local/blob audio playback while network `connect-src` remains IPC-only.
