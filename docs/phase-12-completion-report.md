# Phase 12 completion report

**Status:** The original `0.1.0` Phase 12 artifact set is superseded by the `0.1.1` (`v0.1.1-beta.1`) remote-settings correction. The branch remains unmerged; authenticated client inference and clean-install/upgrade acceptance are still pending. See [release candidate correction](phase-12-release-candidate-correction.md) for the current candidate.

**Integration baseline:** `5622b537eeaa20911bf9dfaf4f1d473dcb57227` (main after Phase 11).
**Phase 09 reconciliation:** `16fcf7e` and `4aabc06` are on this branch; Phase 10/11 behavior and ordered migrations 0009/0010 are retained.
**Original candidate metadata:** THOTH `0.1.0`, application ID `com.thoth.market-intelligence`, x64 Windows MSI and NSIS targets. Rust MSRV remains 1.88.0, `rmcp` remains 3.15.0, and frontend package management remains npm. The corrective candidate increments the application version to `0.1.1`.

## Corrected remote-AI candidate

The `v0.1.1-beta.1` correction is committed as source `4d2e01a4c4bb84a2ef3e53e0ecea69c688828158` on `feature/phase-12-release`. It exposes a dedicated **AI Settings** sidebar destination and adds embedded build identity in **Help & About**. Verification passed: 48 frontend tests, 106 Rust library tests plus 2 MCP integration tests, Rust checks/formatting, and a clean Rust 1.88 Tauri production build that produced both x64 installer formats and all three companion archives. Package paths, build identity, exact checksums, root cause, and unperformed acceptance checks are in [the release candidate correction report](phase-12-release-candidate-correction.md).

Local ignored candidate directory: `release/THOTH-0.1.1-beta.1/`. The 0.1.0 artifacts below remain unchanged and are historical; they are superseded for the user's remote-AI acceptance test. The corrected application has not been installed over the user's existing profile, and authenticated desktop inference remains unverified.

## Delivered

- Windows compatibility, installation, upgrade, backup/restore, troubleshooting, privacy, security, known limitations, and release checklist documentation.
- Windows Tauri bundle configuration for MSI and NSIS. NSIS is configured as a current-user install. WebView2 uses Tauri's bootstrapper download mode when the runtime is unavailable; no Lemonade, model, Tailscale, or driver installation is bundled.
- Standalone `thoth-host`, `thoth-mcp`, and `thoth-service` release binaries.
- Database maintenance CLI for WAL-consistent backups (`VACUUM INTO`), SHA-256 sidecars, integrity/foreign-key/migration-history verification, explicit restore confirmation, pre-restore rollback copies, and staged restore.
- Upgrade fixtures from Phases 06, 08, 10, and 11, preserving representative settings, watchlists, conversations, assistant preferences, and appearance settings through migrations 0001–0010.
- `.gitignore` coverage for generated release output; release binaries and installers are not committed.

## Verification performed

| Check | Result |
|---|---|
| Branch baseline | Created from exact approved main commit `5622b537eeaa20911bf9dfaf4f1d473dcb57227`; no merge into main. |
| Rust toolchain and MCP SDK | Rust 1.88.0 and `rmcp = 3.15.0` retained. |
| npm lockfile install | `npm ci` passed. |
| Frontend tests | Passed: 46 tests across 14 files. |
| Frontend production build | Passed (`tsc -b`, Vite); existing advisory for the 881.86 kB minified JS chunk remains. |
| Rust all-target tests | Passed serially: 106 library tests and 2 MCP transport integration tests; binary targets contain no separate tests. |
| Rust all-target check | `cargo +1.88.0 check --all-targets --locked` passed. |
| Formatting and diff whitespace | Rust formatting check and `git diff --check` passed after removing a trailing blank line in `docs/repository-structure.md`. |
| Windows production desktop build | `npm run tauri -- build --no-bundle` passed using an isolated target directory so the currently running `thoth-mcp.exe` was not disturbed. |
| Windows MSI and NSIS bundles | Both built from the same `0.1.0` metadata. |
| Companion executables | Release build completed for `thoth-host`, `thoth-mcp`, and `thoth-service`. |
| Backup and restore tests | Passed as part of the 106 Rust tests, including checksum verification, rollback copy, confirmation requirement, corrupt-backup rejection, and restore validation. |
| Windows debug Tauri build after maintenance changes | Passed with `npm run tauri -- build --debug --no-bundle`; built `src-tauri/target/phase12-release-build/debug/thoth.exe`. |
| Artifact checksums and archive inspection | Passed: all five SHA-256 entries verified against the generated MSI, NSIS setup, and three companion ZIPs. Each companion archive was inspected and contains its executable, version note, README, example environment file, and related documentation. |
| Prerelease preparation | Draft notes are prepared in `docs/phase-12-prerelease-draft.md`. A GitHub draft release was not created: `gh` CLI is not installed, and the connected GitHub tool exposes read-only release access without a draft-release creation operation. |

## Release artifacts

The `0.1.0` artifacts below are retained as historical evidence only. They do not contain the direct AI Settings entry or the new build identity. The corrected `0.1.1` assets and checksums are documented in the release candidate correction report.

Local, ignored test candidate artifacts are in `release/THOTH-0.1.0-phase-12-test/`:

| Artifact | SHA-256 |
|---|---|
| `THOTH_0.1.0_x64_en-US.msi` | `0d4001421f595cc047d69cf5d01a7dc9b083bb908b81249bff305c0e3691b748` |
| `THOTH_0.1.0_x64-setup.exe` | `203fb63e675ee0f45947bd5bce457e592d1564dfa70094713f16ea0709d34d4c` |
| `THOTH-Host-Windows-x64.zip` | `5c83b00b2f0296c7e0586c0ae555f5f63ee853e8d993111a426daba84a725bfa` |
| `THOTH-MCP-Windows-x64.zip` | `298dcc3185a26f477b6a746a9a11c8889b6fd9b112b2723d159036a86e7190ca` |
| `THOTH-Service-Windows-x64.zip` | `fd201dc5753dd35ab1d2fbe35c2d580040c0ec4468734fd8704d60d292d4d544` |

The checksums are also recorded in the package's `SHA256SUMS.txt`. These local build outputs are test candidates, not approved or published release assets.

No production signing certificate was available in the Windows certificate stores, and SignTool was unavailable. Artifacts are unsigned. Public release requires an explicit decision on signing; checksums do not replace a trusted publisher signature.

## Acceptance still required

- Install each installer independently in a clean Windows profile or VM; observe elevation, WebView2 behavior, shortcuts, data location, launch, and uninstall. Do not install over the existing user environment as a substitute for clean install.
- Test an upgrade from a real supported previous build while preserving market observations, snapshots, rates, watchlists, alerts, conversations, preferences, appearance settings, and Credential Manager secrets.
- Run the desktop acceptance matrix on target Windows hardware, including any AMD Vulkan/NPU/FastFlowLM configurations that will be claimed as supported.
- Complete real host/client tests across the user's gaming PC and a second device, including same-tailnet access, Tailscale Serve HTTPS, model selection, chat/tool calls, Whisper, Kokoro, concurrency, revocation, restart, and recovery. No Funnel, public listener, router forwarding, or public/LAN Lemonade listener is intended.
- Confirm backup/restore with a closed application and all services/MCP processes stopped, then verify restore and rollback behavior on an isolated database/profile.
- Review final artifact archives and hashes, finalize release notes, and prepare the GitHub prerelease draft without publishing. Publishing, stable release status, and merge to main require the user's later acceptance.

## Limits and risks

- Windows 11 x64 is the initial target. Windows 10 22H2 reached end of support on October 14, 2025; only use it where the installed edition remains covered by Microsoft's current security-update lifecycle. No Windows ARM64, macOS, Linux, or Windows Server support is claimed.
- NSIS is configured per-user. MSI scope/elevation and exact shortcut/uninstall behavior require observation on the final package.
- There is no in-app backup UI; backup, verification, and restore are exposed through `thoth-service` CLI commands.
- Clean install, upgrade, hardware matrix, actual multi-machine/Tailscale acceptance, and production signing are not verified by automated tests or local build success.
- Build output has a Vite large-chunk advisory; this does not fail the build.

See [prerelease draft notes](phase-12-prerelease-draft.md), [release checklist](release-checklist.md), [installation](installation.md), [upgrading](upgrading.md), [backup and restore](backup-and-restore.md), and [known limitations](known-limitations.md).
