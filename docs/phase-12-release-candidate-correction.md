# Phase 12 release candidate correction — remote AI discoverability

**Candidate:** `v0.1.1-beta.1` (numeric application version `0.1.1`).
**Branch:** `feature/phase-12-release`.
**Purpose:** Correct the missing/unclear remote-AI entry point and create a build-identifiable Windows candidate for the user's gaming PC.
**Publication:** Not published. Do not merge to `main` or replace the existing production installation before user acceptance.

## Investigation and root cause

Phase 09 remote-client functionality was present in the Phase 12 source before this correction. `AssistantSettings.tsx` already contained local/remote/disabled mode, HTTPS host and client ID fields, masked credential input stored via Windows Credential Manager, connection test, model refresh, and independently selected chat/transcription/speech models. `assistant_test_connection`, remote model discovery/inference paths, Tauri command registration, SQL settings, migration 0009, and the credential store were also present. The frontend component is part of the production build inputs.

The discoverability defect was in application navigation: `AssistantSettings` appeared only inside the generic **Settings** page, while **Assistant** opened the chat experience. There was no direct **AI Settings** navigation item. Thus the remote controls were integrated but hidden one level under a page whose label did not indicate AI connectivity. The prior app also displayed only the numeric `0.1.0` version and did not expose the source commit, so the exact build installed on the gaming PC cannot be established from the supplied acceptance results. The evidence does not let us rule out that the PC was running an older installer as a contributing factor. This candidate makes its version and source build visible.

The correction does not replace the gateway, registration, host registry database, or registered client. The user's physical checks report that Tailscale connectivity, private Serve HTTPS, port 443 reachability, gateway access, unauthenticated HTTP 401, independent client registration, host model allowlisting, client model permissions, and client inference capability permissions passed. Those checks establish the network and authorization layer only; authenticated desktop discovery and inference still require testing with this candidate.

## Corrective changes

- Added **AI Settings** as a direct sidebar destination and moved the existing `AssistantSettings` component out of the generic Settings page. Remote configuration stays available when local Lemonade is absent.
- Clarified that Remote mode does not require a client-side Lemonade installation; kept the Local Lemonade option and independent role selectors.
- Added a separate remote connection status/diagnostic display with sanitized error text. The existing host and account validation remains enforced in Rust; TLS verification and Windows Credential Manager storage remain unchanged.
- Added **Help & About → Build information** with application version, release designation, source commit, UTC build timestamp, and target triple. The data is embedded by `build.rs` at compile time; the running app does not call Git.
- Added `--version` output with the same embedded identity to the host, MCP, and service companion executables.
- Bumped `package.json`, `package-lock.json`, `Cargo.toml`, `Cargo.lock`, and `tauri.conf.json` to numeric `0.1.1`, retaining the app identifier `com.thoth.market-intelligence`, Rust 1.88.0, and `rmcp = 3.15.0`. The prerelease designation is `v0.1.1-beta.1`.
- Added an application-level regression test that follows the sidebar to AI Settings, selects Remote, and confirms the host field appears without a local model runtime. Added About identity assertions.
- Stabilized the existing collection-cancellation test by waiting for the job to be visible before cancellation; made Windows temp-directory cleanup best-effort after completed backup/restore assertions because SQLite may defer releasing WAL/SHM handles until process exit.

## Files changed

Changes cover `package.json`/`package-lock.json`, `src-tauri/Cargo.toml`/`Cargo.lock`/`tauri.conf.json`/`build.rs`, backend build information and companion `--version` commands, `src/app/App.tsx` and `App.test.tsx`, `AssistantSettings.tsx`, and Phase 12 installation, upgrade, troubleshooting, release checklist, limitations, README, implementation-plan, completion, and prerelease documentation.

## Verification

| Check | Result |
|---|---|
| Frontend regression tests | Passed: 48 tests across 14 files, including the new direct navigation and About identity cases. |
| Frontend production build | Passed (`tsc -b`, Vite); the existing >500 kB advisory remains. |
| Rust 1.88 all-target tests | Passed: 106 library tests and 2 MCP transport integration tests. |
| Rust 1.88 all-target checks | Passed with `--locked`. |
| Rust formatting and diff whitespace | Passed. |
| Clean source state | Built from commit `4d2e01a4c4bb84a2ef3e53e0ecea69c688828158`; working tree was clean. |
| Windows Tauri production build | Passed: `npm run tauri -- build`, Rust 1.88, fresh `src-tauri/target/phase12-rc-build`, production frontend rebuilt during packaging. |
| MSI and NSIS | Both built x64. MSI metadata reports ProductName `THOTH`, ProductVersion `0.1.1`; NSIS file metadata reports THOTH `0.1.1`. |
| Companion builds and `--version` | `thoth-host`, `thoth-mcp`, and `thoth-service` built from the same source revision. All three report the same version, release designation, full commit, UTC build time, and target triple. |
| Artifact hashes/manifest | All five package hashes verified against `BUILD-MANIFEST.json` and `SHA256SUMS.txt`; all three ZIP contents inspected. |
| Installed package acceptance | Not run here; see below. |

## Physical acceptance evidence and limits

User-reported checks on the existing host and gaming PC passed for tailnet network access and gateway-side authentication/authorization setup, as listed above. No new gateway database was created or reset, and this work does not revoke or rotate the gaming-PC client.

The exact previous installer version on the gaming PC was not available to inspect. This workspace has no isolated Windows user profile or VM confirmed for safe installer testing. The candidate has not been installed over the user's existing THOTH profile. Therefore install/launch, remote settings persistence after restart, Credential Manager use in the installed candidate, model discovery, Qwen chat/tool execution, Whisper transcription, Kokoro speech, local/remote switching, Phase 10 item intelligence, Phase 11 themes, or a real 0.1.0-to-0.1.1 data/credential upgrade must not be claimed as passed.

## Candidate artifacts

Local output directory: `release/THOTH-0.1.1-beta.1/` (ignored by Git), built from source commit `4d2e01a4c4bb84a2ef3e53e0ecea69c688828158`, build time `2026-12-19T04:56:01.0539169Z`, target `x86_64-pc-windows-msvc`:

- `THOTH_0.1.1_x64-setup.exe`
- `THOTH_0.1.1_x64_en-US.msi`
- `THOTH-Host-Windows-x64.zip`
- `THOTH-MCP-Windows-x64.zip`
- `THOTH-Service-Windows-x64.zip`
- `SHA256SUMS.txt`, `RELEASE-NOTES.md`, and `BUILD-MANIFEST.json`

Exact installer paths:

- `C:\Users\ruben\OneDrive\Desktop\Projects\Thoth\release\THOTH-0.1.1-beta.1\THOTH_0.1.1_x64-setup.exe`
- `C:\Users\ruben\OneDrive\Desktop\Projects\Thoth\release\THOTH-0.1.1-beta.1\THOTH_0.1.1_x64_en-US.msi`

SHA-256:

| Artifact | SHA-256 |
|---|---|
| `THOTH_0.1.1_x64-setup.exe` | `f8a8ce6b00a7a4fd5f9940b70e046ca639ca928e37da5f84b0b0e6bc42189f66` |
| `THOTH_0.1.1_x64_en-US.msi` | `e4d5b592fb368bfd018ee4518c276bfe66a218590a17eb3038ac65fcccbc965d` |
| `THOTH-Host-Windows-x64.zip` | `e53688218a61c9de2f95fa99e8536b8e8682ae9172c09979a6276bf4451ed845` |
| `THOTH-MCP-Windows-x64.zip` | `52acef54000999c62f2d1597d2c5a82cfdbdf7d560533709a65b36f62fcf0952` |
| `THOTH-Service-Windows-x64.zip` | `c0cdec3b381ffbe08ed89d371a32dd4f904d68851849bb6f7dfe6aadd9b2ca9d` |

The same values are in `SHA256SUMS.txt` and `BUILD-MANIFEST.json`. The packages are unsigned in this environment; verify hashes before use, and do not treat them as signed production releases.

## Remaining user acceptance

After reviewing this branch and the manifest, install the candidate on the gaming PC only when ready to test. Confirm About shows `v0.1.1-beta.1` and the intended commit. Open **AI Settings** from the sidebar, configure the existing HTTPS host and registered client ID/credential, test the connection, refresh models, then test remote inference, tool calls, transcription, and speech. The release remains a beta candidate until those real tests and a separate upgrade-preservation check pass.
