# THOTH Phase 12 prerelease draft

**State:** Draft release notes prepared. Not published. The artifacts below are local test candidates and must not be presented as an accepted production release before the remaining gates in `phase-12-completion-report.md` pass.

## Highlights

- Windows x64 desktop packaging with MSI and per-user NSIS installer options.
- Separate Windows x64 companion packages for the remote AI host, MCP server, and collection/maintenance service.
- Windows installation, compatibility, upgrade, security, troubleshooting, and backup/restore guidance.
- WAL-aware SQLite backup, integrity and migration-history verification, checksums, and explicitly confirmed restore with pre-restore rollback copy.
- Phase 09 implementation reconciled with the Phase 10/11 code and ordered database migrations.

## Test candidate assets

Local files are in the ignored `release/THOTH-0.1.0-phase-12-test/` folder. They are unsigned and have not passed clean-profile install, upgrade, uninstall, or real-device acceptance. `SHA256SUMS.txt` in that directory lists the verified hashes for all five packages.

## Before publishing

- Complete independent clean-profile install/uninstall checks for MSI and NSIS and verify upgrade preservation from a supported previous build.
- Complete target hardware and actual-device remote-host/Tailscale acceptance.
- Resolve production code signing and document the trusted publisher identity.
- Review the final assets and known limitations; publish only after acceptance.

## Known limitations

- Windows 11 x64 is the initial target. Windows 10 is conditional on a currently supported security-update lifecycle. Windows ARM64, macOS, Linux, and Windows Server are not supported.
- WebView2 bootstrapper download may require internet access. THOTH does not install Lemonade, model weights, Tailscale, drivers, or MCP clients.
- No automatic updater is included. Desktop backup/restore UI is not included; maintenance is via `thoth-service` CLI.
- Remote gateway/Tailscale behavior remains subject to multi-machine acceptance. THOTH does not configure Funnel or expose Lemonade on a public/LAN listener.
