# Assistant privacy and data handling

## Local AI

When Local Lemonade is selected, prompts, bounded assistant context, tool definitions/results and transcription audio go to the configured numeric-loopback Lemonade endpoint on the same device. Lemonade is a separate process. Its deployment may use CPU, AMD GPU/Vulkan, AMD NPU/FastFlowLM or another local backend. Market data remains in THOTH's local SQLite database; Poe.ninja is contacted only when collection is explicitly or automatically scheduled under the user's collection settings.

## Remote private AI

When Remote THOTH AI Host is selected, the selected prompt and context, applicable tool descriptions/results, selected microphone WAV for transcription, or selected response text for remote TTS are sent over verified HTTPS through Tailscale Serve to the configured host. The host forwards inference to its own loopback Lemonade service. The host can process the submitted content, but the gateway does not persist prompts, conversations or recordings. The client's SQLite database, market observations, watchlists, unrelated settings and local tool execution remain on the client. The host stores its client registry, credential hashes, permission/model grants and host configuration, not the client's database or conversation history. Tailscale handles device identity, connection and routing metadata required to operate its private network; THOTH does not send data through Funnel.

## Market source

THOTH's Rust poe.ninja adapter sends only the requests needed to retrieve documented public PoE2 league, currency and stash market data, with the configured identifying User-Agent/contact when supplied. The network provider necessarily observes the request and source IP. THOTH does not send Path of Exile account credentials, private stash data, assistant prompts, conversation history or personal watchlists to poe.ninja.

## Speech providers

Microphone access starts only after explicit push-to-talk action. No wake word, background recording or always-listening mode exists. Whisper transcription uses the selected local or configured remote provider. Temporary recordings are removed after transcription by default. Optional retained recordings stay in app data and are tracked by file metadata.

ElevenLabs is a separate third-party cloud speech provider. It is disabled by default, requires explicit enablement and consent, and receives the selected response text and the provider credential for speech generation. It does not receive microphone recordings or the conversation database. Do not enable it if that transfer is not acceptable.

## Retention, credentials and revocation

Conversation history remains in the user's local SQLite database and can be disabled, cleared, exported, deleted, or aged by the configured retention. Database backups do not include Windows Credential Manager secrets. Lemonade, remote-gateway and ElevenLabs credentials are stored through Windows Credential Manager, not ordinary settings, SQLite, the frontend bundle or conversation exports. A change to the Windows user profile/credential store may require credentials to be entered again.

Revoke a remote installation's access in the host registry using the per-client revoke command; the host checks its enabled state on requests. Tailscale reachability is a separate access boundary: remove or change its device-sharing/grant policy as appropriate. Revocation at either layer blocks that path. Remove or rotate stored credentials in Assistant Settings when changing a remote host.

The frontend CSP allows `data:` and `blob:` media for synthesized playback and limits application network connections to Tauri IPC. See [remote AI security](remote-ai-security.md), [host setup](remote-ai-host-setup.md), and [privacy policy details](assistant-privacy.md).
