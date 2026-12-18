# Phase 09 completion report

**Status:** Implemented and verified on the feature branch; not merged.
**Branch:** `feature/phase-09-remote-ai-hosting`
**Baseline:** `f2e5b1317eba3e5f3d7d9d3788e6a8ff75ec2da0`
**Implementation commit:** `d539d63` (`feat: implement remote AI hosting and Tailscale connectivity`).
**Final report:** included in the branch tip commit.

## Delivered in this branch

- Standalone `thoth-host.exe` and a separate host registry database. The gateway binds only to `127.0.0.1`; Lemonade must use numeric loopback HTTP. Defaults are gateway port 13307 and Lemonade port 13305.
- Inference-only authenticated routes for model discovery/details/options, chat completions, transcription, speech and health. Chat SSE streams are forwarded; dropping the client response stream drops upstream consumption. The gateway never exposes Lemonade administration or arbitrary URL routes.
- High-entropy one-time client credentials, SHA-256 hashes in host SQLite, constant-time hash comparison, client ID binding, per-request enabled-state checks, and local CLI rotation/revocation.
- Empty-by-default host model allowlist, individual client model grants and least-privilege default capabilities (`model.read`, `inference.chat`). Operators can independently grant transcription/TTS. Only downloaded, compatible models allowed by both host and client are returned.
- Request size/token/audio-duration/queue/time limits, two global inference permits, one chat lane plus one speech lane, and one active operation per client/model.
- Opt-in client Remote THOTH AI Host mode using verified HTTPS. Non-secret settings remain on the client; the credential is stored through Windows Credential Manager. Model discovery, chat, transcription and Kokoro use the selected remote endpoint. Existing market tools and permissions remain client-side; conversation history remains in each client's SQLite database.
- Six remote AI/Tailscale documents plus updates to README, changelog, architecture, implementation plan, repository structure and assistant/Lemonade/privacy setup.

## Verification record

| Check | Result |
|---|---|
| Branch/worktree baseline | Started clean from current `origin/main` at `f2e5b131` |
| Rust MSRV / MCP SDK | Preserved Rust 1.88.0 and `rmcp = 3.15.0` |
| npm package manager | npm only; no package dependency changes intended |
| Frontend tests | Passed: 31 tests across 10 files |
| Frontend production build | Passed (`tsc -b` and Vite production build); Vite reports the existing large-chunk advisory for the 853 kB JS bundle |
| Rust all-target tests | Passed serially: 93 unit tests and 2 MCP transport integration tests |
| Rust all-target checks | Passed with `cargo check --all-targets --locked` |
| Endpoint/request validation | Passed: Lemonade paths are restricted to loopback origin; speech speed, format, voice and input are bounded |
| Windows Tauri development build | Passed: `npm run tauri:dev` started Vite and launched `target\debug\thoth.exe`; process was stopped with Ctrl+C |
| Host process / local Lemonade live proxy | Pending; requires an available Lemonade server and downloaded/allowed models |
| Remote HTTPS certificate and Tailscale Serve | Not configured or changed by THOTH; manual host-side verification pending |
| Same-tailnet / shared-device acceptance | Pending on the actual devices and tailnet |
| Multi-client concurrency / chat / Whisper / Kokoro | Automated unit coverage added for authentication, revocation, recipes and WAV multipart validation; live multi-client acceptance pending |
| Screenshots | None captured |

## Tailscale and Lemonade verification

The installed Tailscale client reported version 1.106.5. Its CLI help confirmed the current `tailscale serve --bg 13307` form and `tailscale serve status`. A read-only Serve status attempt was denied by the local Tailscale daemon pipe permissions (`Access is denied`), so no existing Serve configuration was inspected or changed. The host setup follows the current [Tailscale Serve CLI documentation](https://tailscale.com/docs/reference/tailscale-cli/serve). THOTH uses Serve, not Funnel.

Lemonade's current API documentation confirms `GET /v1/models` reports a `downloaded` flag and warns that optional model paths can reveal local usernames/cache layout. THOTH does not request path inclusion and strips path/configuration-sensitive fields from remote model metadata. Recipe defaults are honored only when no explicit deployment label is present.

## Known limits and acceptance still needed

- The host CLI provides foreground start/Ctrl+C stop, configuration/status, client list/register/rotate/revoke, per-client capability/model grants, and model allowlist management. It does not provide a separate live process-control interface, active-request/queue dashboard, or operational request log viewer.
- Automated gateway tests do not replace live validation against the MinisForum's Lemonade install, trusted Tailscale HTTPS certificate, same-tailnet policy, shared-device quarantine, or the primary/gaming/cousin installations. No running Lemonade service or registered external clients were used for this verification pass.
- The Tailscale Serve command and HTTPS endpoint must be configured and verified manually. THOTH does not install services, scheduled tasks, firewall rules, port forwarding, or Tailscale policy.
- No Phase 10 work was started. Phase 09 must remain on this feature branch until desktop acceptance and explicit merge approval.

## Commit record

- Implementation: `d539d63`.
- Completion report: included in the branch tip commit.
