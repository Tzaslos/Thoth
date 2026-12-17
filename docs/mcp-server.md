# THOTH MCP server

`thoth-mcp` is an independent MCP process. It opens the same local SQLite database and applies the same embedded SQLx migrations as THOTH; it does not start a collection scheduler. `THOTH_DATABASE_PATH` selects a local database when needed. MCP tools and resources are authorized by the shared Rust permission service.

## Requirements and build

- Rust 1.88.0 or newer on Windows MSVC.
- The server uses the official `rmcp` Rust SDK, pinned to 3.15.0, with macros, JSON Schema, server, stdio and Streamable HTTP server features.

```powershell
cargo build --release --manifest-path src-tauri/Cargo.toml --bin thoth-mcp
```

## Transports

### stdio

```powershell
src-tauri\target\release\thoth-mcp.exe --stdio
```

The MCP host starts and supervises the process. Standard output is reserved for MCP JSON-RPC; diagnostics use standard error. Closing stdin shuts down the stdio session.

### Streamable HTTP

```powershell
src-tauri\target\release\thoth-mcp.exe --http
```

The server listens on `http://127.0.0.1:13306/mcp`. Set `THOTH_MCP_PORT` to choose another local port. It never binds to a wildcard or remote interface. Every request requires a registered client's bearer credential, and non-local origins are rejected. Stop the process with Ctrl+C.

Both transports negotiate MCP protocol version `2025-11-25`. Read tools use local data. `request_market_refresh` can enqueue a supported refresh through the existing collection service after identity, permission and network policy checks; it accepts no URL or arbitrary HTTP parameters. The server does not expose credentials or local filesystem paths in results.

See [tool contracts](mcp-tools.md), [client setup](mcp-client-setup.md), and the [completion report](phase-04-completion-report.md). Phase 07 adds permission-scoped watchlist and alert mutations, audited in the local watchlist audit table.

## Security boundary

Register clients and grant permissions in the desktop's MCP Management view. stdio requires a registered `THOTH_MCP_CLIENT_ID`; HTTP requires the generated per-client bearer token. The original token is shown only once and stored in Windows Credential Manager. See the [security model](security-model.md), [client permissions](client-permissions.md), and [network policy](network-access-policy.md). Remote access remains disabled.
