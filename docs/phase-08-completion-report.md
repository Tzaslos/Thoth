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

## Assistant tool-availability follow-up

Review of the reported refusals found that `assistant_model_capabilities` had no saved compatibility result for the selected Qwen model. Since THOTH only supplies market tools to models that pass the in-app probe, the model received a text-only request and incorrectly answered as though THOTH could not access local market data. The market database itself contained recent currency observations; the assistant had not been granted tools for that request.

The Assistant now displays whether tool support is loading, unverified, unavailable, or ready for the selected model, and offers a one-click compatibility test when needed. Text-only context now explains the compatibility limitation and directs the model not to claim the product lacks local data access or to guess market facts.

Follow-up verification:

| Check | Result |
|---|---|
| `npm test` | Passed: 7 files, 14 tests |
| `npm run build` | Passed; Vite reports an 835.14 kB minified JavaScript chunk advisory (500 kB threshold) |
| `cargo +1.88.0 test --all-targets --offline -- --test-threads=1` | Passed: 66 library tests and 2 MCP transport integration tests; no failures |
| `cargo +1.88.0 check --all-targets --offline` | Passed |
| `cargo fmt --all -- --check` | Passed with installed stable formatter |
| Windows Tauri development build | Compiled and launched successfully; in-app probe and end-to-end market question were not completed in this follow-up session |
| `git diff --check` | Passed |

The desktop run confirmed the selected league has collected currency data (for example, 21.94 Chaos Orbs per Divine Orb, observed at 2026/12/18 07:35:34). No collection or database mutation was triggered by the diagnosis. The capability probe remains available in the Assistant UI so the user can enable tools for the selected model when Lemonade is reachable.

### Streaming error diagnostics

A subsequent runtime log showed the collection cycle had completed before a later assistant request failed. The Lemonade SSE parser previously replaced provider error events with a generic message. It now surfaces the provider's message, bounded to 400 characters, and uses an explicit fallback if the event has no message. This distinguishes assistant-stream failures from collection failures and makes the next diagnosis actionable.

| Check | Result |
|---|---|
| `cargo +1.88.0 test --all-targets --offline -- --test-threads=1` | Passed: 68 library tests and 2 MCP transport integration tests; no failures |
| `cargo +1.88.0 check --all-targets --offline` | Passed |
| `cargo fmt --all -- --check` | Passed with installed stable formatter |

### Model discovery and independent provider selection

Follow-up work adds live Lemonade model discovery and model-specific diagnostics for chat, tool calling, transcription, and TTS. The settings page now has independent selections for the chat model, Whisper model, and Kokoro model. Discovery preserves supported model metadata while redacting filesystem paths. User-initiated checks save per-task status and bounded failure details; transcription and speech generation do not run automatically. The selected Kokoro model is sent to Lemonade for speech synthesis. Migration 8 preserves existing model choices and prior tool-calling compatibility results while adding the TTS selection.

The installed Lemonade 11.6.0 service returned six downloaded models. The individual model detail endpoint is available. Its `/options` endpoint returns HTTP 404, so effective backend options remain “not reported” and the UI presents a concise unsupported-endpoint message. No device configuration is changed and no models are downloaded or loaded by THOTH. The desktop UI was launched and reviewed with the independent model selectors populated. No new Whisper or TTS inference test was run during this implementation; those checks remain explicit user actions.

| Check | Result |
|---|---|
| `npm test` | Passed: 8 files, 16 tests. |
| `npm run build` | Passed; Vite reports an 842.79 kB minified JavaScript chunk advisory (500 kB threshold). |
| `cargo +1.88.0 test --all-targets --offline -- --test-threads=1` | Passed: 72 library tests and 2 MCP transport integration tests. |
| `cargo +1.88.0 check --all-targets --offline` | Passed. |
| `cargo fmt --all -- --check` | Passed with the installed stable formatter. Rust 1.88.0 does not have the rustfmt component installed. |
| Windows Tauri development app | Compiled and launched successfully; the main window rendered. Its normal startup collection completed job 36 with 1,468 records. The app was stopped after review. |
| `git diff --check` | Passed. |

### Deployment-label and transcription validation correction

Model eligibility now follows the documented labels exactly: `chat` requires `chat`; `tool_calling` requires both `chat` and `tool-calling`; `transcription` requires `transcription`; and `tts` requires `tts`. Both frontend chat selectors, the speech selectors, and the tool-call test affordance use the same checks. The label regression cases cover chat plus tool-calling, tool-calling alone, chat-transcription alone, transcription, realtime-transcription alone, and TTS.

Transcription tests now reject HTTP-success responses with missing or whitespace-only text. The provider error message is retained for failure classification and diagnostics; an empty transcript is classified as an invalid response.

| Check | Result |
|---|---|
| `npm test` | Passed: 8 files, 18 tests (including the saved-model settings layout case). |
| `npm run build` | Passed; Vite reports an 843.69 kB minified JavaScript chunk advisory (500 kB threshold). |
| `cargo +1.88.0 test --all-targets --offline -- --test-threads=1` | Passed: 74 library tests and 2 MCP transport integration tests. |
| `cargo +1.88.0 check --all-targets --offline` | Passed. |
| `cargo fmt --all -- --check` | Passed with the installed stable formatter. Rust 1.88.0 remains unchanged; its rustfmt component is not installed. |
| Windows Tauri development build | Compiled and launched successfully. |
| Rust MCP dependency | `rmcp` remains 3.15.0. |

### Voice pipeline reliability correction

The push-to-talk path now captures mono Float32 PCM directly from Web Audio, resamples it to 16 kHz, and builds signed PCM16 RIFF/WAVE data before invoking the selected Whisper model. Microphone capture no longer uses MediaRecorder output or `decodeAudioData`. Microphone permission remains tied to explicit push-to-talk activation; release, cancellation, and the configured duration limit stop tracks, disconnect nodes, and close the AudioContext. The separate file-picker transcription test still decodes a user-selected file.

Frontend voice errors normalize Tauri error objects, `Error` values, and strings, redact credentials, and avoid showing `[object Object]`. Synthesis, audio response validation, and browser playback errors have distinct messages. Kokoro and ElevenLabs HTTP failures include provider, status, bounded safe message, and classification. The selected Kokoro model and configured voice id continue to reach the local endpoint unchanged. Automatic cloud-to-local fallback remains configurable, is constructed only after a cloud failure, respects cancellation, and retains both provider failures when both attempts fail. Existing explicit cloud consent remains enforced.

Whisper requests use the selected `assistant_whisper_model_id`. HTTP/API, backend/device-removed, model-unavailable, timeout, invalid WAV, and empty-transcription failures are classified separately. Empty text remains a failed transcription; Whisper errors do not alter the reasoning or speech model selections.

| Check | Result |
|---|---|
| `npm test` | Passed: 10 files, 30 tests. |
| `npm run build` | Passed. Vite reports an 848.90 kB minified JavaScript chunk advisory (500 kB threshold). |
| `cargo +1.88.0 test --all-targets --offline -- --test-threads=1` | Passed: 85 library tests and 2 MCP transport integration tests. |
| `cargo +1.88.0 check --all-targets --offline` | Passed. |
| `cargo fmt --all -- --check` | Passed with installed stable rustfmt. Rust 1.88.0 remains installed and unchanged. |
| Windows Tauri debug build (`npm run tauri build -- --debug --no-bundle`) | Passed; built `src-tauri/target/debug/thoth.exe`. The app was not launched, so no startup collection or live inference was triggered. |
| Tauri package mismatch check | Ran during build; no mismatch warning was reported. |
| Rust MCP dependency | `rmcp` remains 3.15.0. |
| `git diff --check` | Passed after the report update. |

Live microphone, Whisper, Kokoro playback, tool-call, and consented ElevenLabs checks remain acceptance actions on the user's MinisForum. No NPU behavior is assumed, and no driver, Lemonade configuration, or model download was changed.

### Kokoro WAV test regression correction

The local speech test's RIFF validation required the declared RIFF container size to equal the entire HTTP response size. The validator now walks the RIFF chunks, requires a valid format and non-empty audio chunk, and trims bytes after the declared container before returning audio. This accepts a valid WAV body with trailing transport bytes while still rejecting truncated chunks. The selected model and voice checks are unchanged.

| Check | Result |
|---|---|
| `cargo +1.88.0 test --all-targets --offline -- --test-threads=1` | Passed: 86 library tests and 2 MCP transport integration tests. |
| `cargo +1.88.0 check --all-targets --offline` | Passed. |
| `cargo fmt --all -- --check` | Passed with installed stable rustfmt. |
| `npm run tauri build -- --debug --no-bundle` | Passed; rebuilt the Windows debug executable. Vite reports an 848.93 kB minified chunk advisory. The app was not launched. |
| `git diff --check` | Passed. |

The revised local speech test should be retested in the desktop app; this correction was verified with a regression fixture, not live inference against the user's Lemonade instance.

### Lemonade 11.6 WAV size-sentinel correction

Follow-up diagnosis against the running local Lemonade 11.6.0 endpoint found the precise WAV response shape: `audio/wav`, mono 24 kHz IEEE-float audio, and `0xFFFFFFFF` sentinel values in both the RIFF container size and the data chunk size. The previous chunk parser treated those sentinel sizes as an invalid/truncated file. Kokoro now interprets them using the complete buffered response length, validates the chunks, and writes concrete RIFF/data sizes into the returned WAV before THOTH stores or plays it. Regression coverage now exercises the sentinel headers through the provider request and still rejects truncated audio chunks.

| Check | Result |
|---|---|
| `cargo +1.88.0 test --all-targets --offline -- --test-threads=1` | Passed: 86 library tests and 2 MCP transport integration tests. |
| `cargo +1.88.0 check --all-targets --offline` | Passed. |
| `cargo fmt --all -- --check` | Passed with installed stable rustfmt. |
| Windows Tauri debug build (`npm run tauri build -- --debug --no-bundle`) | Passed; built `src-tauri/target/debug/thoth.exe`. Frontend build passed with the 848.93 kB chunk-size advisory. |
| Tauri package mismatch check | Ran during build; no mismatch warning was reported. |
| `git diff --check` | Passed. |

The local API response was inspected without modifying Lemonade configuration, models, or drivers. Desktop playback should be retested after restarting with the newly built executable.

### Recipe-default eligibility revision

Follow-up review confirmed that Lemonade recipes define deployment defaults when there is no explicit deployment label. THOTH now resolves explicit deployment first, then recognized recipe defaults (`llamacpp`, `flm`, `ryzenai-llm`, `vllm`, and `cloud` to chat; `whispercpp` to transcription; `kokoro` to TTS). Capability labels are kept separate. An explicit deployment overrides a conflicting recipe default. The backend validates effective chat deployment before accepting chat requests or tool-calling probes; probes additionally require the `tool-calling` capability, and a successful real probe remains mandatory before tools are exposed.

Rust returns explicit, inferred, and effective deployment values and capabilities to the frontend. Selectors use that data, keep all downloaded models visible, and disable only those that do not qualify for the selected task. Qwen with an `flm` recipe and `tool-calling` capability is eligible for chat and tool-calling testing without an explicit `chat` label. Dedicated transcription still requires effective `transcription`; `chat-transcription` and `realtime-transcription` do not grant file-transcription eligibility. Non-empty transcription validation and device-removed error classification are preserved.

| Check | Result |
|---|---|
| `npm test` | Passed: 8 files, 18 tests. |
| `npm run build` | Passed; Vite reports an 844.43 kB minified JavaScript chunk advisory (500 kB threshold). |
| `cargo +1.88.0 test --all-targets --offline -- --test-threads=1` | Passed: 75 library tests and 2 MCP transport integration tests. |
| `cargo +1.88.0 check --all-targets --offline` | Passed. |
| `cargo fmt --all -- --check` | Passed with installed stable rustfmt; Rust 1.88.0 remains unchanged. |
| Windows Tauri development build | Compiled and launched successfully. |
| `rmcp` | Remains 3.15.0. |
| `git diff --check` | Passed. |

All downloaded models are visible in the Assistant model pickers. Task-compatible models remain selectable; models whose labels do not qualify for that task are listed as disabled choices with the missing label explained. This keeps Qwen discoverable without presenting its current `tool-calling` label as a substitute for `chat`. The tool test explains that both `chat` and `tool-calling` labels are required. The settings selector stays within its card, and frontend verification passed 18 tests after this adjustment.

### Recipe-aware Lemonade deployment defaults

Model eligibility now resolves deployment from an explicit `chat`, `transcription`, or `tts` label first, then from a recognized Lemonade recipe only when no explicit deployment label exists. Defaults include `llamacpp`, `flm`, `ryzenai-llm`, `vllm`, and `cloud` as chat; `whispercpp` as transcription; and `kokoro` as TTS. Capability labels remain separate from deployment labels. `chat-transcription` and `realtime-transcription` do not imply file transcription. Rust returns explicit, inferred, and effective deployment modes plus advertised capabilities, and the frontend bases eligibility on those returned fields. All downloaded models remain visible in the selectors; ineligible choices are disabled.

Tool-calling probes require effective chat deployment and the `tool-calling` capability. A successful real runtime probe is still required before THOTH exposes tools to that model. Empty transcription results remain invalid, and provider error classifications including device-removed are retained.

| Check | Result |
|---|---|
| `npm test` | Passed: 8 files, 18 tests. |
| `npm run build` | Passed; Vite reports an 844.43 kB minified JavaScript chunk advisory (500 kB threshold). |
| `cargo +1.88.0 test --all-targets --offline -- --test-threads=1` | Passed: 75 library tests and 2 MCP transport integration tests. |
| `cargo +1.88.0 check --all-targets --offline` | Passed. |
| `cargo fmt --all -- --check` | Passed with the installed stable formatter. Rust 1.88.0 remains unchanged; its rustfmt component is not installed. |
| Windows Tauri development build | Compiled and launched successfully. |
| Rust MCP dependency | `rmcp` remains 3.15.0. |
