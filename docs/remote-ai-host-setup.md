# Remote AI host setup (Windows)

## Prerequisites

- Lemonade Server running on the host at `http://127.0.0.1:13305` (or a custom numeric loopback URL).
- Tailscale connected to the intended tailnet.
- A downloaded Lemonade model approved for remote use.
- Build `thoth-host.exe` from the repository's `src-tauri` crate.

Build the standalone executable with:

```powershell
cargo build --release --manifest-path src-tauri/Cargo.toml --bin thoth-host
```

The host binary is standalone; it does not launch the THOTH desktop UI or connect to the client's THOTH database. It creates a separate `host-registry.sqlite3` in `%LOCALAPPDATA%\THOTH` by default. Configure `THOTH_HOST_DATABASE_PATH` to use another location.

## Configure and run

PowerShell example:

```powershell
$env:THOTH_HOST_PORT = "13307"
$env:THOTH_LEMONADE_ENDPOINT = "http://127.0.0.1:13305"
.\thoth-host.exe status
.\thoth-host.exe models
.\thoth-host.exe allow-model "Qwen3-Coder-30B-A3B-Instruct-GGUF"
.\thoth-host.exe serve
```

The listener is hard-bound to `127.0.0.1`; a non-loopback Lemonade URL is rejected. If Lemonade is configured with an API key, the host reads `lemonade_api_key` from Windows Credential Manager under the existing `THOTH.Assistant` service. No key is printed. Start it in a terminal and stop it with Ctrl+C. `status` prints configuration and enabled-client count; `clients` lists registry metadata. `models` reports downloaded models and allowlist status. A model must be explicitly allowed before any client can discover or use it.

Register a separate credential for every installation:

```powershell
.\thoth-host.exe register "Ruben Gaming PC"
.\thoth-host.exe client-model "<client-id>" "Qwen3-Coder-30B-A3B-Instruct-GGUF" on
```

Before granting a client, add its selected model to the host allowlist with `thoth-host.exe allow-model <model-id>`. Registration prints a client ID and one-time credential; copy both directly into that installation's Assistant Settings. New registrations have no model grants and begin with only `model.read` and `inference.chat`. Enable speech explicitly with `thoth-host.exe capability <client-id> inference.transcription on` and/or `thoth-host.exe capability <client-id> inference.tts on`. Never reuse a credential across machines. `client-model <client-id> <model-id> on|off` and `capability <client-id> <capability> on|off` manage individual grants. `rotate <client-id>` issues a new credential once; `revoke <client-id>` immediately disables the identity and clears its stored hash.

The current CLI runs the host in the foreground. Windows startup automation, services, scheduled tasks and firewall rules are not installed. If you choose to configure startup later, do that explicitly through Windows. After restart, confirm Lemonade and Tailscale are connected, then start the host again.

## Tailscale Serve

After the local listener is running, configure Serve manually:

```powershell
tailscale serve --bg 13307
tailscale serve status
```

The current Tailscale CLI syntax was checked against the installed client and [Tailscale's Serve CLI documentation](https://tailscale.com/docs/reference/tailscale-cli/serve). Serve proxies the loopback port over private tailnet HTTPS. Use the node's HTTPS MagicDNS hostname in each client. Do not use Funnel, router port forwarding, or expose Lemonade's port. Verify the resulting hostname, certificate and access policy from the Tailscale admin environment before giving clients the endpoint.

The gateway does not change Tailscale configuration or Windows network permissions. The actual Serve configuration must be reviewed and enabled by the host administrator.
