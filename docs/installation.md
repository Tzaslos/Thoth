# THOTH Windows installation

## Supported release targets

The initial release target is Windows 11 x64. Windows 10 x64 is conditional: Windows 10 22H2 reached end of support on October 14, 2025. Installations should use the Microsoft Extended Security Updates program or an edition with a separately supported lifecycle; THOTH does not extend Windows support. Windows ARM64, macOS, Linux, and Windows Server are not supported release targets.

## Requirements

- Windows 11 x64, or Windows 10 22H2 with current applicable security updates/ESU.
- A working Microsoft Edge WebView2 Runtime. Windows 11 includes it. The Tauri installer uses its supported WebView2 bootstrapper mode if the runtime is missing; the bootstrapper downloads the runtime and therefore needs internet access. THOTH does not install Lemonade, models, Tailscale, drivers, MCP clients, or background services.
- The desktop installer is for end users. Visual Studio C++ Build Tools, Windows SDK, Rust 1.88.0 and Node.js/npm are development/build prerequisites, not user requirements.
- Local inference requires a separately installed and configured Lemonade provider and compatible downloaded models. Remote-client mode does not require Lemonade or model weights on the client. A dedicated AI host requires its own Lemonade installation.

## Install

The corrected physical acceptance candidate is **THOTH `0.1.1` (`v0.1.1-beta.1`)**. Confirm this release designation in **Help & About → Build information** after launch. The source commit, UTC build time, and target architecture are embedded in the application.

Use either the NSIS setup executable or MSI from the same release. Verify the published SHA-256 checksum before launch. The NSIS package is configured for the current Windows user and should not require elevation. The MSI follows the WiX package's installation scope and may request elevation; use the NSIS installer when a per-user installation is preferred. Do not install both formats over one another.

The application name is THOTH and its application identifier is `com.thoth.market-intelligence`. The installer creates the application shortcut; the exact start-menu path and uninstall behavior must be confirmed against the tested release artifacts before public release. Open **AI Settings** directly from the left sidebar to choose Local Lemonade or Remote THOTH AI Host. Remote mode does not require Lemonade on the client.

## First run

THOTH creates its SQLite database under `%APPDATA%\com.thoth.market-intelligence\thoth.sqlite3` and applies ordered SQLx migrations at startup. It can start without a market source, local model provider, or remote host. A network connection is needed for poe.ninja collection. Choose local AI, a configured remote THOTH host, or Disabled in **AI Settings**. ElevenLabs is a separate cloud speech service and requires its explicit consent setting.

See [upgrading](upgrading.md), [backup and restore](backup-and-restore.md), [Windows compatibility](windows-compatibility.md), [assistant client setup](assistant-client-setup.md), and [remote AI host setup](remote-ai-host-setup.md).
