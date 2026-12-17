# Security model

Phase 05 centralizes MCP identity, permission and network decisions in Rust. The desktop UI only invokes typed Tauri commands and presents results. The same permission service is used by stdio and Streamable HTTP clients.

## Client identity and authentication

Clients are registered in SQLite with a generated stable ID, display name, transport type, enabled state and registration/last connection timestamps. A new client has no permissions. MCP `clientInfo` metadata is informational and is never an identity credential.

stdio uses the explicitly configured `THOTH_MCP_CLIENT_ID` environment variable. The server checks that ID and transport against an enabled registered client for every protected tool and resource. This relies on the local Windows user account, executable permissions and trusted local MCP host configuration; it does not defend against another process running as the same Windows user.

Streamable HTTP listens on `127.0.0.1:13306` by default and requires an individual `Authorization: Bearer` token on every request. Tokens contain 256 random bits. SQLite stores only SHA-256 token hashes; validation compares hashes in constant time. The original credential is held in Windows Credential Manager. Tokens are shown once, can be rotated or revoked, and can be configured to expire after 30, 90 or 365 days. HTTP origin validation remains enabled. The server never binds a non-loopback address in this phase.

## Permission precedence

Every protected MCP operation must resolve to a registered enabled identity, then pass the operation's local permission. An explicit client denial or absent permission denies access. The groups are `market.read`, `market.history.read`, `market.analytics.read`, `market.refresh`, `sources.read`, and `collection.status.read`. MCP clients cannot edit client registrations, permissions, credentials, network settings or approvals.

Local database reads are separate from external network access. Global AI network mode applies only to AI initiated requests; it does not pause the independent scheduled collector.

## Refresh security boundary

`request_market_refresh` accepts a league ID, optional enabled category IDs, and a bounded approval ID. It accepts no URL, method, headers or arbitrary request parameters. The existing Rust collection service performs the work. Duplicate league jobs remain guarded by the existing collection-job uniqueness rule.

The source adapter requires HTTPS, the exact `poe.ninja` host, the documented league/exchange/stash endpoint paths, no redirects, a request timeout, a 4 MiB response limit, and DNS resolution to public addresses. Resolved addresses are pinned for each request to close DNS rebinding between validation and connection. The MCP HTTP server remains loopback only.

## Approval lifecycle

In Ask mode, a request creates a five-minute pending record and returns immediately. The desktop can approve, reject or cancel it. A retry must carry the approval ID and match the same client, league and exact category set. An approved record is atomically consumed once. Requests are rate bounded per client and globally; the queue allows at most three pending requests per client and twenty globally.

In Approved sources mode, the client must have `market.refresh` and an explicit `poe_ninja / market_refresh` grant. Disabled mode rejects every AI initiated external request before collection starts. An approval never grants a different source or operation.

## Credentials and audit

Credential hashes, lifecycle timestamps and IDs are kept in SQLite; plaintext bearer secrets are not. The OS keyring entry is deleted on rotation and revocation. Audit rows record client/transport, operation, source, league/categories where applicable, decision, approval, duration and a safe failure classification. Tokens, API secrets and request headers are excluded. UI queries return at most 200 most recent records; the database applies configurable 7–3650 day retention on startup and defaults to 90 days.

## Boundaries and limitations

- Local stdio identity trusts the current Windows account and local launcher configuration.
- The supported HTTP deployment is loopback only. Tailscale, public exposure and central/hybrid deployment are deferred.
- Permission checks govern MCP access. They do not replace Windows account security or protect a compromised local process.
- An accepted refresh returns a run ID; collection continues asynchronously in the shared collector.
- The initial external source and operation are fixed to poe.ninja market refresh. Arbitrary browsing, trading, stash access and account credentials are excluded.
