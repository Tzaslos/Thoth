# THOTH MCP server

`thoth-mcp` is an independent, read-only MCP process. It opens the same local SQLite database and applies the same embedded SQLx migrations as THOTH; it does not start a collection scheduler. `THOTH_DATABASE_PATH` selects a local database when needed.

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

The server listens on `http://127.0.0.1:13306/mcp`. Set `THOTH_MCP_PORT` to choose another local port. It never binds to a wildcard or remote interface in Phase 04. Requests with non-local origins are rejected. Stop the process with Ctrl+C.

Both transports negotiate MCP protocol version `2025-11-25`. Tools perform local reads only: they do not trigger collection, accept arbitrary URLs, or mutate market data. The server does not expose credentials or local filesystem paths in results.

See [tool contracts](mcp-tools.md), [client setup](mcp-client-setup.md), and the [completion report](phase-04-completion-report.md).

## Security boundary

HTTP access is restricted to loopback and intended for a local compatible host. There is no authentication, client registration, or per-client permission layer in this phase. Do not forward this port or make it remotely reachable. Remote access and permissions belong to later approved phases.
