# Remote AI security and privacy

## Boundaries

- `thoth-host` listens only on `127.0.0.1`; Lemonade remains on numeric loopback. The host rejects a non-loopback Lemonade endpoint.
- Clients require HTTPS, a registered client ID and a bearer credential. Credential comparison uses constant-time byte comparison; only SHA-256 credential hashes are stored in the host registry. Rotation/revocation is checked against the registry per request.
- Model access requires a downloaded, recipe/deployment-compatible model on the host allowlist. The allowlist starts empty. Model IDs and request content are validated; the gateway constructs all Lemonade URLs itself.
- The gateway exposes inference and health routes only. Administration is local CLI-only. No host file, shell, database or THOTH tool API is exposed.
- Chat requests are limited to 2 MiB, at most 100 messages and 8192 requested output tokens. Audio request bodies are limited to 16 MiB and WAV duration to 120 seconds. Text input is limited to 10,000 characters. Queue waits are bounded at 20 seconds.
- Two inference operations may run globally: one chat and one speech operation, with one active operation per client and model. This leaves a speech lane available during long chat generations.
- Streaming response bodies retain their concurrency permits until completion or client disconnect, which drops the upstream response stream.
- Prompt/audio payloads are not written to the host registry or operational logs by the gateway. The client may retain conversation/audio locally according to its settings.

## Data sent to the remote inference host

Chat sends the current user message, selected conversation context, tool definitions and any tool results returned by client-side execution. Transcription sends the selected microphone recording as a bounded WAV upload. Speech generation sends selected response text and speech settings. The host forwards these requests to its local Lemonade instance and returns the results.

The complete THOTH database, watchlists, unrelated settings, client Windows credentials and ElevenLabs credentials are not sent. Market tool execution remains on the originating client. ElevenLabs is a separate cloud provider, enabled only through its independent client-side configuration and consent.

Remote Assistant mode displays a remote/Tailscale indicator and warns when recording audio will be sent to the host. Remote AI is opt-in; there is no silent cloud fallback. When offline, failures are returned to the client and its saved conversation remains local.

## Threat limits

Tailscale Serve limits transport reachability to the tailnet but is not a substitute for THOTH credentials. Shared-node quarantine and tailnet grants still apply. The host uses a 20-second queue timeout and 120-second HTTP client timeout; Lemonade/model runtime behavior can still vary. Host operators can grant models and capabilities per client through the local CLI. The current admin CLI does not expose active-request inspection or operational request logs.
