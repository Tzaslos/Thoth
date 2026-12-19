# Security model

Phase 05 centralizes MCP identity, permission and network decisions in Rust. The desktop UI invokes typed Tauri commands and presents results. MCP tools share the Rust permission service; optional Phase 09 remote inference is a separate loopback gateway with per-client credentials and grants.

## Client identity and authentication

Clients are registered in SQLite with a generated stable ID, display name, transport type, enabled state and registration/last connection timestamps. A new MCP client has no permissions. MCP `clientInfo` metadata is informational and is never an identity credential.

stdio uses the explicitly configured `THOTH_MCP_CLIENT_ID` environment variable. Streamable HTTP listens on `127.0.0.1:13306` by default and requires an individual bearer token on every request. SQLite stores only SHA-256 token hashes; validation compares hashes in constant time. Credentials are shown once, can be rotated or revoked, and may have an expiration. MCP HTTP never binds a non-loopback address.

## Permission precedence

Every protected MCP operation must resolve to a registered enabled identity, then pass the operation's local permission. An explicit denial or absent permission denies access. MCP clients cannot edit client registrations, permissions, credentials, network settings or approvals. Local database reads are separate from external network access; the source policy does not pause the independent scheduled collector.

## Refresh security boundary

`request_market_refresh` accepts validated league/category identifiers and a bounded approval ID, not arbitrary URLs, methods or headers. The Rust collection service performs work. poe.ninja requests use fixed HTTPS hosts and paths, no redirects, bounded timeout/response size, and public-address DNS checks with resolved address pinning.

## Remote inference boundary

The optional `thoth-host.exe` gateway binds only to `127.0.0.1` and proxies a fixed inference API to the host's loopback Lemonade listener. Tailscale Serve may proxy its loopback port through tailnet HTTPS. The desktop client validates HTTPS and stores each host credential in Windows Credential Manager. Each request binds client identity to its bearer credential and checks enabled state, capability and model grants. Host model exposure is allowlisted and restricted to downloaded compatible models. The host never receives access to client SQLite files or runs client THOTH tools; market tools execute locally on the client. Prompts/audio are processed by the configured remote inference host but are not retained by the gateway. See [remote AI architecture](remote-ai-architecture.md) and [remote AI security](remote-ai-security.md).

Tailscale Serve is not Funnel. THOTH does not configure Funnel, router port forwarding, public/LAN gateway listeners, or public/LAN Lemonade listeners. Tailscale Serve access controls are additional to THOTH's client credentials and grants, not a replacement. Do not disable certificate validation.

## Approval lifecycle

In Ask mode, a request creates a bounded pending record and requires explicit approval bound to the requesting client and exact source/operation. In Approved mode, the client must have the required permission and source grant. An approval never grants a different source or operation.

## Credentials and audit

Plaintext MCP and remote-host bearer credentials are kept in the appropriate local Windows Credential Manager entries; host registry data stores hashes and lifecycle metadata. Assistant and provider API keys also remain in Credential Manager. Logs, errors, MCP responses, default exports and diagnostics must not include tokens, API secrets or request authorization headers. Remote service logs must not contain prompt bodies, audio or generated conversation content.

## Boundaries and limitations

- Local stdio identity trusts the current Windows account and launcher configuration.
- MCP Streamable HTTP is loopback-only. Remote AI uses its separate loopback gateway behind configured, verified Tailscale Serve HTTPS.
- Permission checks govern MCP access. They do not replace Windows account security or protect a compromised local process.
- The initial public data source is poe.ninja. Arbitrary browsing, trading, private profile access, stash access and account credentials are excluded.
- Tailscale policy, Serve configuration, client sharing and host reachability require operator setup and verification.
