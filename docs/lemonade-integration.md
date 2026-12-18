# Lemonade integration

Local mode speaks the OpenAI-compatible Lemonade API over HTTP on numeric loopback only. The default endpoint is `http://127.0.0.1:13305`. Endpoints with DNS names, non-loopback IPs, HTTPS, paths, queries, fragments, or URL credentials are rejected. Opt-in Remote THOTH AI Host mode uses a separate verified HTTPS gateway URL. There is no automatic cloud LLM fallback.

| Purpose | Route |
|---|---|
| Discover models | `GET /v1/models` |
| Inspect one model | `GET /v1/models/{id}` |
| Read effective per-model options | `GET /v1/models/{id}/options` |
| Check local service health | `GET /api/v1/health` |
| Chat and stream | `POST /v1/chat/completions` |
| Transcribe WAV | `POST /v1/audio/transcriptions` |
| Kokoro speech | `POST /v1/audio/speech` |

The downloaded model list is read at runtime; THOTH does not request catalog-only models or absolute checkpoint paths. Settings can refresh discovery and read model metadata plus effective backend/device options where the Lemonade version supports those routes. Metadata is sanitized before it reaches the frontend. No settings are posted to Lemonade and model discovery does not load or download models.

Settings keeps independent chat, transcription, and local speech model selections. Models are filtered by the advertised task labels; the compatibility mapping also recognizes `tool-calling` and `chat-transcription` as chat-capable labels because installed Lemonade 11.6.0 does not emit `chat` for those installed models. These labels describe advertisement only. User-initiated tests persist runtime results independently by model and task. Chat tools stay disabled until the selected model passes the harmless forced function-call probe. Transcription tests require a short recording selected by the user. Local TTS tests synthesize and play a short sample. Tests do not run during application startup.

The task capability table stores passed/failed state, timestamp, failure classification, and a bounded sanitized failure message. Device-removal errors are retained for inspection and are not retried automatically. A test failure for one modality does not change the selections or availability of the other modalities. User-configurable temperature, response-token and context limits are bounded in Rust.

## Development-machine compatibility check

The installed server reported Lemonade `11.6.0`. The installed `Qwen3-Coder-30B-A3B-Instruct-GGUF` returned a structured `get_leagues` function call in a live probe (22.9 seconds). `gemma4-it-e4b-FLM` was advertised with a tool-calling label and loaded on the NPU, but a live request returned HTTP 500 with a device-removed error; labels are not treated as proof of runtime support. No automatic model substitution was made. `whisper-v3-turbo-FLM` accepted WAV transcription; one speech probe had a minor recognition error. `kokoro-v1` produced WAV audio successfully.

The local installation returned 404 for `/v1/docs`, `/openapi.json`, and `/v1/models/{id}/options`. `GET /v1/models/{id}` worked. THOTH reports effective options as unavailable and continues to show list metadata without guessing backend/device settings. The current list returns `tool-calling`, `chat-transcription`, and modality labels, but not the newer `chat` label. The installed process listened on all IPv4 interfaces (`0.0.0.0:13305`). The THOTH client only targets loopback, but the Lemonade server's separate listener remains a machine configuration to restrict to loopback.
# Remote gateway behavior

When **Remote THOTH AI Host** mode is selected, the assistant uses the remote endpoint for Lemonade-compatible model listing/details, chat, transcription and TTS. Remote models are filtered by host allowlist, downloaded status and the effective deployment. Recipe defaults follow Lemonade's model semantics; see the [Lemonade OpenAI API documentation](https://lemonade-server.ai/docs/api/openai/) and [Lemonade API reference](https://lemonade-server.ai/docs/api/lemonade/).

The remote gateway is not a remote Lemonade administration proxy. It does not expose model download/load/unload or other administrative endpoints. The local assistant mode and its numeric loopback-only validation remain the default.
