# MCP client setup

THOTH is provider-independent. Any MCP host capable of launching a local stdio process can use the server; no OpenAI API key or model-specific dependency is required. Build the release binary first (see [MCP server](mcp-server.md)). Replace the sample path with the absolute location of this checkout.

## Codex / stdio example

First register a stdio client in THOTH's **MCP Management** section and grant the local data permissions it needs. Configure the generated client ID as `THOTH_MCP_CLIENT_ID`. For an MCP host that accepts a JSON server configuration, use the equivalent of:

```json
{
  "mcpServers": {
    "thoth": {
      "command": "C:\\path\\to\\Thoth\\src-tauri\\target\\release\\thoth-mcp.exe",
      "args": ["--stdio"],
      "env": { "THOTH_MCP_CLIENT_ID": "<registered-client-id>" }
    }
  }
}
```

The example omits `THOTH_DATABASE_PATH` so the server uses the same per-user application database default as the desktop. If you use a custom database location, add `THOTH_DATABASE_PATH` with that machine's local path. Use the host's documented MCP settings location and restart/reload that host after adding the entry.

## HTTP-capable local hosts

Register a Streamable HTTP client in the desktop, grant its data permissions, and create a bearer credential. Start `thoth-mcp.exe --http`; configure the client for `http://127.0.0.1:13306/mcp` and send `Authorization: Bearer <token>`. Copy the secret when it is displayed; THOTH will not reveal it again. If changing the port through `THOTH_MCP_PORT`, use the same port in the client. The server is loopback-only and must not be exposed through a reverse proxy, firewall rule, tunnel, or port forward.

## Local models

A local model does not connect directly to THOTH. Run it through a local MCP-compatible host that supports stdio or Streamable HTTP, then register the same process/endpoint there. THOTH does not call model-provider APIs.

After connecting, inspect the advertised tools and try `get_leagues` or `get_market_overview`. Empty results mean the selected local database has no corresponding collected data. MCP reads saved data only; run collection from the THOTH desktop/service separately.
