# Remote AI architecture

THOTH Remote AI separates inference from each user's THOTH installation. The standalone `thoth-host.exe` process proxies a narrow set of authenticated inference requests to Lemonade. It never opens the desktop database or runs THOTH market tools.

```mermaid
flowchart LR
  C[THOTH client<br/>local SQLite, tools, permissions] -->|HTTPS via tailnet<br/>client ID + bearer credential| S[Tailscale Serve]
  S -->|127.0.0.1:13307| G[THOTH Remote AI Gateway]
  G -->|HTTP loopback only<br/>127.0.0.1:13305| L[Lemonade Server]
  G --- H[(Separate host registry DB)]
```

Each installation retains its own conversations, settings, market data, watchlists and permissions. The host registry stores client identities, credential hashes, grants and model allowlist entries. It does not store prompt bodies, conversations or audio.

The only remotely exposed application routes are model discovery/detail/options, chat completions, audio transcription, audio speech and authenticated health. There are no remote administration routes. Host operations use the local `thoth-host` CLI.

The client executes THOTH tool calls locally through its own permission service. Prompt context can include user messages, relevant conversation context, tool definitions and tool results returned by the client. The host sees only the inference request necessary to answer that turn.

The gateway binds exclusively to `127.0.0.1`. Tailscale Serve terminates tailnet HTTPS and proxies to that loopback listener. THOTH uses Serve, never Funnel. Funnel is a separate public exposure feature and is outside this design.

See [host setup](remote-ai-host-setup.md), [Tailscale setup](tailscale-setup.md), [client registration](client-registration.md), [security](remote-ai-security.md) and [troubleshooting](remote-ai-troubleshooting.md).
