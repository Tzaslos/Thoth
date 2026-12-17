# Phase 05 completion report — permissions, security and MCP management

Date: 17 December 2026

Repository: `Tzaslos/Thoth`

Branch: `feature/phase-05-permissions-security`

Phase 04 merge commit: `2f5ce8ee6da172758dcc4051c9845b502d02b95b`

## Scope delivered

- Added migration `0005_permissions_security.sql` for registered MCP clients, per-client permission assignments, hashed HTTP credential metadata, explicit source grants, time-limited approvals, and indexed security/network audit records. Existing market tables and snapshots are preserved.
- Added reusable Rust permissions services for client registry and identity, bearer authentication, permission evaluation, network policy, approval lifecycle, audit queries/retention, and rate limiting. New clients have no permissions. stdio identity uses configured `THOTH_MCP_CLIENT_ID`; client-provided MCP metadata is not trusted as identity.
- HTTP clients use individual 256-bit random bearer secrets. Only SHA-256 hashes and lifecycle metadata are stored in SQLite; the original value is stored in Windows Credential Manager and displayed once. Credential expiry, rotation and revocation are enforced. Hash equality uses constant-time comparison.
- Protected existing MCP tools and resources with registered-client and permission checks. Added `request_market_refresh`, which accepts validated league/category IDs and an optional approval ID, never a URL or arbitrary HTTP parameters, and delegates to the shared collection engine.
- Implemented Disabled, Ask and Approved sources AI network modes, explicit per-client source grants, five-minute request approvals bound to client/source/league/category set, single-use approval consumption, queue limits and per-client/global rate limits. Scheduled/manual collection operates independently of AI policy.
- Restricted external market requests to HTTPS poe.ninja fixed endpoint paths, validated and pinned public DNS results, disabled redirects, bounded request duration and a 4 MiB response cap. MCP Streamable HTTP continues to bind only to loopback and requires bearer authentication and origin validation.
- Added client and network management screens with per-client permissions, client status, credential lifecycle and expiry, source grants, global policy, approval queue/history, audit activity and configurable retention. Updated the Overview copy to describe MCP permissions accurately.
- Network audit records include MCP decisions and results and collection HTTP results for MCP, manual and scheduled source requests. Secrets and bearer tokens are excluded. Audit results are bounded to the newest 200 rows; retention defaults to 90 days and is configurable from 7 to 3650 days.

## Desktop screenshots

The screenshots were captured from the Windows development app using an isolated empty-state database:

- [MCP Management](screenshots/phase-05-mcp-management.jpg)
- [Permissions and Network Access](screenshots/phase-05-network-access.jpg)

## Verification

- `npm ci`: passed; 244 packages installed, zero reported vulnerabilities. npm emitted an install-script allowlist notice for esbuild; frontend tests/build and Tauri dev launch succeeded.
- Frontend tests: **8 passed** across 4 files.
- `npm run build`: passed. Vite emitted the existing advisory that the main JavaScript chunk exceeds 500 kB.
- Rust all-target tests, with the repository's Rust 1.88-compatible locked dependencies in offline mode: **51 passed** (49 library tests and 2 MCP transport integration tests); no failures.
- `cargo check --all-targets --locked --offline`: passed.
- Windows Tauri development app: `npm run tauri:dev` compiled and launched `thoth.exe`. The window rendered the Overview, sidebar and both Phase 05 sections. Startup output contained no Tauri version mismatch warning. The development process was stopped after inspection.
- Phase 04 `rmcp = 3.15.0` and Rust MSRV `1.88.0` are preserved.

## Documentation

Updated README, changelog, architecture, dependencies, implementation plan, MCP server/tool/client setup documents and the Phase 04 follow-up report. Added [security model](security-model.md), [client permissions](client-permissions.md), [network access policy](network-access-policy.md) and [audit logging](audit-logging.md).

## Known limitations

- stdio identity trusts the local Windows user and trusted local launcher configuration; it does not defend against another process running as that user.
- Streamable HTTP remains loopback-only. Public listeners, Tailscale, remote/central deployment and hybrid configuration are deferred.
- The only approved external source and operation are the fixed poe.ninja market refresh endpoints. Arbitrary browsing, player account access, private stash access, trading, watchlists and AI price predictions remain out of scope.
- Refresh calls return a run identifier and execute through the existing collector; the MCP request does not wait for the entire collection cycle.
- Windows dev launch was verified. A release installer/package build was not part of this phase verification.

## Git result

The implementation and this report are committed and pushed to `feature/phase-05-permissions-security`. See the delivery summary for commit SHAs and final Git status. Phase 05 has not been merged to `main`; Phase 06 has not started.
