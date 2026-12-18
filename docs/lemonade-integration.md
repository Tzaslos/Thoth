# Lemonade integration

THOTH speaks the OpenAI-compatible Lemonade API over HTTP on numeric loopback only. The default endpoint is `http://127.0.0.1:13305`. Endpoints with DNS names, non-loopback IPs, HTTPS, paths, queries, fragments, or URL credentials are rejected. The HTTP client bypasses proxy settings. There is no cloud LLM fallback.

| Purpose | Route |
|---|---|
| Discover models | `GET /v1/models` |
| Check local service health | `GET /api/v1/health` |
| Chat and stream | `POST /v1/chat/completions` |
| Transcribe WAV | `POST /v1/audio/transcriptions` |
| Kokoro speech | `POST /v1/audio/speech` |

The model list is read at runtime; THOTH does not hard-code a model inventory. Users select a downloaded model. A harmless forced function-call probe is available in Settings and is stored per model. Until that probe passes, chats run without tools; THOTH never tries to extract a tool call from prose. User-configurable temperature, response-token and context limits are bounded in Rust.

## Development-machine compatibility check

The installed server reported Lemonade `11.6.0`. The installed `Qwen3-Coder-30B-A3B-Instruct-GGUF` returned a structured `get_leagues` function call in a live probe (22.9 seconds). `gemma4-it-e4b-FLM` was advertised with a tool-calling label and loaded on the NPU, but a live request returned HTTP 500 with a device-removed error; labels are not treated as proof of runtime support. No automatic model substitution was made. `whisper-v3-turbo-FLM` accepted WAV transcription; one speech probe had a minor recognition error. `kokoro-v1` produced WAV audio successfully.

The local installation returned 404 for `/v1/docs` and `/openapi.json`; route behavior was probed directly. The installed process listened on all IPv4 interfaces (`0.0.0.0:13305`). The THOTH client only targets loopback, but the Lemonade server's separate listener remains a machine configuration to restrict to loopback.
