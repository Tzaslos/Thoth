# THOTH troubleshooting

## Application does not open

Confirm Windows x64 compatibility and WebView2 Runtime availability. Use the event/log diagnostic message and preserve its safe failure classification. Do not delete the user's database to resolve a startup or migration error. Back it up before repair. See [upgrading](upgrading.md).

## Market data is empty or stale

THOTH reads saved market data locally. Run a collection only when you explicitly want a new poe.ninja request. Check selected league, category, source health and observation timestamps. A successful HTTP request does not make an old market observation fresh.

## Local AI is unavailable

Local AI requires Lemonade running on the configured loopback endpoint and an independently downloaded compatible model. Model discovery and advertised labels do not guarantee inference, audio, device/backend, or tool-calling success. Run the specific model test and retain its diagnostic classification.

## Remote AI is unavailable

Remote mode is configured under the dedicated **AI Settings** item in the left sidebar. The ordinary Assistant page is the chat experience; the general Settings page contains application preferences. Confirm **Help & About → Build information** reports `v0.1.1-beta.1` before troubleshooting an older installation. In versions before this correction, AI connection settings were nested inside the general Settings page and there was no dedicated navigation entry.

Check that the host is running, the client ID and credential match the independent host registry, its model is downloaded and allowlisted, and the per-client capability/model grant is enabled. Verify the exact HTTPS MagicDNS origin and certificate through Tailscale Serve. THOTH does not configure Serve. Do not use Funnel, port forwarding, or an untrusted TLS bypass. Host-side remote inference failures do not indicate a client-side market-data failure.

## Whisper or Kokoro fails

Check the selected independent transcription or speech model and the provider's backend/device. A valid HTTP status is not sufficient: transcription must return non-empty text and speech must return valid audio. Runtime model/backend limitations are environment-specific.

## Upgrade or migration failure

Close THOTH. Keep the original database and logs intact. Do not reset SQLx migration history or remove migration files. Verify the migration order and use a known-good backup only after its integrity check passes. Report the exact migration number and message.

## Installer warning or checksum mismatch

An unsigned build can trigger Windows SmartScreen. Verify the artifact using the checksum published through the release channel; if the checksum differs, do not launch the file. Contact the release owner with artifact name and checksum.

See [known limitations](known-limitations.md) and [release verification](phase-12-completion-report.md).
