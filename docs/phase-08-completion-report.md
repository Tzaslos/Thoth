# THOTH Phase 08 Completion Report

**Phase:** AI Assistant and Voice Integration
**Branch:** `feature/phase-08-assistant-voice`
**Base:** `31f819294f0389773929db97f95c5c14492842c9`
**Implementation commit:** `958a93ba2df769040b2b1e5f5ffd5f807c82abf6`
**Status:** Implemented and verified on the feature branch. Not merged to `main`; Phase 08 acceptance remains with the user.

## Delivered

- Added a dedicated Assistant page and a persistent floating panel backed by the same conversation experience.
- Added Lemonade model discovery, health check, selection, streaming chat, cancellation, and an explicit structured tool-call compatibility probe. Tool calls are only enabled after a successful probe for that model.
- Added 19 read-only assistant tools routed through Rust application services and the existing permission engine. The assistant has a fixed system-managed desktop identity with five read permissions. No refresh, arbitrary network, shell, code, or filesystem tools are exposed.
- Added local conversation storage, bounded recent-message context, retention, rename/delete controls, export, and optional audio retention. Destructive conversation deletion requires confirmation. Credentials are stored with Windows Credential Manager.
- Added explicit push-to-talk capture, mono 16 kHz PCM WAV conversion, Lemonade Whisper transcription, editable transcript, cancellation, and temporary recording cleanup.
- Added a shared TTS provider interface for local Kokoro and consent-gated ElevenLabs, with configurable provider selection and local fallback. Provider audio is cancellable and playback can be stopped.
- Updated project documentation and added assistant architecture, Lemonade, voice, permissions, privacy, and client setup guides.

## Lemonade and voice compatibility

Preflight used the installed Lemonade Server 11.6.0.

- `Qwen3-Coder-30B-A3B-Instruct-GGUF` returned a structured `get_leagues` function call in a live compatibility probe (22.9 seconds).
- `gemma4-it-e4b-FLM` advertised tool calling but its live request failed with HTTP 500 and a device-removed error. THOTH does not switch models automatically. Tool calling remains disabled for a model until its own probe succeeds.
- `whisper-v3-turbo-FLM` accepted WAV transcription; the sample had a minor recognition error.
- `kokoro-v1` returned WAV audio successfully.
- ElevenLabs was not live-tested because no credential or cloud consent was supplied. Cloud speech defaults off.
- Lemonade's `/v1/docs` and `/openapi.json` returned 404 during inspection; the required routes were tested directly.
- The installed Lemonade process was observed listening on `0.0.0.0:13305`. THOTH only permits numeric loopback endpoints and targets `127.0.0.1`; THOTH does not configure the separate Lemonade listener.

## Interface review

The dedicated Assistant page and floating panel were launched in the Windows desktop app and visually reviewed. The screenshots were displayed during the implementation session; no screenshot files were saved into the repository.

The page exposes conversation selection, model selection, new conversation, export/delete, message entry, push-to-talk, streaming stop, retrieved tool-result provenance, and response playback. The floating panel shows the same controls and conversation.

## Verification

| Check | Result |
|---|---|
| `npm ci` | Passed using npm; no pnpm or Yarn introduced |
| `npm test` | Passed: 7 files, 13 tests |
| `npm run build` | Passed; Vite reports an 833.78 kB minified JavaScript chunk advisory (500 kB threshold) |
| `cargo +1.88.0 test --all-targets --offline -- --test-threads=1` | Passed: 65 library tests and 2 MCP transport integration tests; no failures |
| `cargo +1.88.0 check --all-targets --offline` | Passed |
| `cargo fmt --all -- --check` | Passed with the installed stable formatter |
| `npm run tauri:dev` | Passed with an isolated Cargo target; launched the Windows desktop app |
| `npm run tauri:build` | Passed with an isolated Cargo target; produced MSI and NSIS installers |
| Rust dependency constraints | Rust MSRV remains 1.88.0; `rmcp` remains 3.15.0 |
| Git whitespace check | `git diff --check` passed |

The default Cargo release target contained two old `thoth-mcp.exe` processes that could not be stopped from this workspace. The release build therefore used an isolated target directory and completed without disturbing them.

## Coverage and known limitations

- Automated tests cover endpoint allowlisting, bounded/injection-aware context, read-only tool registry, WAV validation, audio path containment, explicit cloud consent, and the existing application regressions. The existing MCP transport integration tests still pass.
- Model compatibility was checked live against Lemonade. An end-to-end assistant conversation executing a market tool through the selected Qwen model was not recorded in the desktop session.
- Tool results are shown as provenance and quality cards with expandable structured data; specialized valuation/conversion cards and Recharts history graphs are not implemented yet.
- Context is bounded by recent-message character count; older messages are not summarized.
- ElevenLabs synthesis, quota/error behavior, and automatic fallback from a live ElevenLabs failure remain unverified without cloud credentials/consent.
- Whisper recognition quality depends on the selected model; the sample had a minor transcription error.
- Provider response audio is buffered before playback rather than played in chunks as it arrives. TTS audio latency was not measured; the successful Qwen function-call probe took 22.9 seconds.

## Git delivery

The implementation commit is pushed to `origin/feature/phase-08-assistant-voice`. This report records the implementation SHA; it is updated in a follow-up documentation commit. No merge to `main` is included.
