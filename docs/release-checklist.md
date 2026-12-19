# THOTH release checklist

This checklist is a gate, not a statement that every item has passed. Record environment, expected result, actual result, pass/fail, evidence and limitations in `docs/phase-12-completion-report.md`.

## Source and compatibility

- [ ] Phase 12 branch starts at the exact current main commit.
- [ ] Phase 09 implementation is reconciled without losing Phase 10/11 or migration 0010.
- [ ] Rust 1.88.0, `rmcp = "=3.15.0"`, npm and package-lock are retained.
- [ ] Windows 11 x64 tested; Windows 10 support is conditioned on current Windows security support.
- [ ] CPU, AMD Vulkan, AMD NPU/FastFlowLM and remote-host configurations are separately recorded where available.
- [ ] Eight themes, accessibility, all market, assistant, MCP and watchlist workflows regress.

## Package and sign

- [ ] Product metadata, app ID, icons, version and installer metadata agree.
- [ ] About screen reports version, release designation, source commit, UTC build time and target architecture; companion `--version` output matches.
- [ ] `AI Settings` is directly accessible from the sidebar in the packaged app without a local Lemonade runtime.
- [ ] Debug and release desktop binaries build.
- [ ] MSI and NSIS are built and independently installed, launched, upgraded and uninstalled on a clean test system.
- [ ] Per-user/elevation behavior, WebView2 prerequisite behavior, shortcuts, install paths and removal behavior are observed.
- [ ] `thoth-host.exe`, `thoth-mcp.exe`, and `thoth-service.exe` are built and each release ZIP has its README/config template/version and SHA-256.
- [ ] Code-signing certificate availability is recorded. Unsigned artifacts state the SmartScreen implications and have checksums.
- [ ] No databases, credentials, local configuration, model weights, test fixtures, or build caches are in packages.

## Data and security

- [ ] Phase 01/02/06/08/10/11 database fixtures migrate without losing data; migrations 0009 and 0010 remain ordered and recorded.
- [ ] Upgrade preserves observations, snapshots, rates, watchlists, alerts, conversations, settings, appearance and remote AI config.
- [ ] Credential Manager entries survive ordinary upgrades; secrets never enter database backups or logs.
- [ ] Backup passes integrity check; fresh install plus restore passes; failed restore rolls back safely.
- [ ] Review MCP, gateway, TLS, loopback, limits, database access, CSP, external images, audio retention, ElevenLabs consent and diagnostic redaction.
- [ ] Verify Tailscale Serve HTTPS; no Funnel, router forwarding, or public/LAN Lemonade listener.

## Acceptance and delivery

- [ ] Clean install and upgrade tests use isolated Windows test profiles/databases.
- [ ] Same-tailnet, gaming-PC and separate-tailnet client checks are individually recorded.
- [ ] Qwen chat/tool execution, Kokoro, Whisper, concurrency, revocation, host restart and recovery are tested.
- [ ] Prepare a GitHub prerelease draft with installation, release notes, checksums and known limitations.
- [ ] Do not publish the release, merge to main, or mark stable until explicit acceptance.
