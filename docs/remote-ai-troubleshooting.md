# Remote AI troubleshooting

## Client cannot connect

1. Confirm the host process is running and prints `127.0.0.1:13307`.
2. On the host, verify Lemonade responds locally at `http://127.0.0.1:13305` (or the configured loopback URL).
3. Run `tailscale serve status` and confirm Serve targets port 13307. Check the Tailscale client is online on both devices.
4. Open the MagicDNS HTTPS origin from the client device and confirm the certificate validates. THOTH rejects HTTP and invalid HTTPS endpoints.
5. Check client ID and credential. Rotate a lost/uncertain credential, then update it in Windows Credential Manager.
6. For shared devices, verify the recipient accepted the share and the current tailnet access policy permits reaching the host.

## No models appear

The host model allowlist starts empty. Run `thoth-host.exe models`, confirm the model is downloaded, then allow it with `thoth-host.exe allow-model <model-id>`. Only recipe/deployment-compatible chat, transcription or TTS models are exposed. Lemonade's model discovery API defaults to downloaded models; the gateway never downloads or loads one automatically.

## Queue busy or inference fails

The gateway starts with two total slots, with one lane reserved for chat and one for speech, plus one active operation per client and model. A queue wait over 20 seconds returns a structured busy error. Check Lemonade availability and the selected backend. Restarting THOTH is not required for ordinary host connection failures; messages remain in the local conversation history.

## Tailscale commands

The app never resets or edits Serve configuration. Use `tailscale serve status` to inspect it and `tailscale serve reset` only if you intentionally want to clear Serve configuration. Do not run Funnel or configure router port forwarding for THOTH.
