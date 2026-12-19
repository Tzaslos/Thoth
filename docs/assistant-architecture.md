# Assistant architecture

The desktop Assistant page and floating panel are one mounted React experience. They share a Rust `AssistantService`, active conversation, event stream, model setting, and tool history. Local mode calls Lemonade at the configured numeric loopback HTTP address. Opt-in remote mode calls the configured verified HTTPS THOTH gateway. Both modes call THOTH domain services through the client's allowlisted tool executor; the remote host never executes THOTH tools or connects to the client's database.

Each request has a cancellation token. Model output streams as Tauri events. Tool calling is off unless the user has run a structured tool-call probe for the selected model and the recorded result is supported. Each conversational turn is capped at six tools; each tool is capped at 30 seconds. Tool results are persisted as visible structured results and reinjected using OpenAI tool-message format. Hidden reasoning fields are discarded.

Conversation retention is local and configurable. Context construction retains the most recent messages within a configured character budget; it does not yet generate a summary of older turns. If history storage is disabled, the conversation lives in memory only. Migration 0007 creates tables for conversations, messages, model capability results, and optional retained audio file metadata.

Voice recognition begins only after push-to-talk activation. WebView audio is decoded and resampled to mono PCM16 WAV, 16 kHz, then sent to Lemonade Whisper. Temporary recording files are removed with a drop guard. Retention is off by default. TTS uses a shared Rust `TtsProvider` contract. Kokoro is local; ElevenLabs is enabled only with cloud consent and sends only the response text requested for synthesis.

## Known implementation limits

- Tool results are rendered as provenance/status cards with expandable structured JSON. Specialized valuation, chart, and mover visualizations are not yet provided.
- SSE response text is streamed; generated TTS audio is accumulated from the provider stream before being transferred to the WebView for playback.
- Audio output uses one browser audio element and can be stopped/cancelled. It is not chunked to the audio device while the provider response is arriving.
- The client rejects non-loopback Lemonade URLs. The installed Lemonade process on the development machine was observed listening on `0.0.0.0:13305`; THOTH does not change that separate server's bind configuration.

The assistant's allowlisted `get_item_attributes` tool reuses local poe.ninja metadata through the shared Market Explorer service and existing `market.read` permission. After `search_market_items`, the assistant may request source modifier fields for a result. It must state when a field is absent, distinguish retrieved values from interpretation, and avoid claiming that source-level metadata is the randomized roll on an individual listing or that a modifier changed price without market evidence.

For questions about tracked items, the assistant first calls `find_tracked_items`. That read-only tool searches active watchlists across saved leagues and returns exact item, league, and category identifiers. The assistant reuses those identifiers for follow-up queries instead of guessing from the application's selected league. The tool uses the fixed `watchlist.read` permission and does not trigger collection or network requests.

- Local Lemonade endpoints remain numeric loopback HTTP only. Remote mode accepts HTTPS origins only and requires an independently registered gateway credential. Lemonade remains a separate process; THOTH does not change its bind configuration.

See [remote AI architecture](remote-ai-architecture.md) for the Phase 09 host boundary and transmitted data.
