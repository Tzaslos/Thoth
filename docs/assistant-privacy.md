# Assistant privacy

- Lemonade inference and Whisper transcription use a configured numeric loopback IP only. No hosted language-model fallback exists.
- Market data is retrieved by Rust domain services; the assistant does not directly connect to poe.ninja.
- Microphone capture occurs only after explicit push-to-talk activation. No wake word, background recording, or always-listening mode exists.
- Conversation history is stored locally in SQLite and can be disabled, cleared, exported, deleted, and aged by retention days. Hidden reasoning is not stored.
- Push-to-talk audio retention defaults off. Temporary audio is removed after transcription. Optional retained recordings stay in application data and are tracked by file metadata, not as SQLite blobs.
- ElevenLabs is a cloud provider. It is disabled by default, requires explicit consent and enablement, and receives only the specific response text being spoken. Microphone recordings, credentials and conversation history are not sent to ElevenLabs.
- Lemonade and ElevenLabs credentials remain in Windows Credential Manager, never ordinary app settings, SQLite, the frontend, or conversation export.
- The frontend CSP allows `data:` and `blob:` media for synthesized playback; `connect-src` remains restricted to Tauri IPC.

The Lemonade server's own bind address is separate from the THOTH client allowlist. The installed development instance was listening on `0.0.0.0:13305`; restrict that service listener to loopback in Lemonade configuration when deploying on a networked machine.
# Remote AI privacy

Remote mode transmits the selected prompt and context for chat, tool definitions/results that the client includes, microphone WAV audio for transcription, or selected response text for TTS. The remote host forwards inference to its loopback Lemonade service and does not persist prompts, conversations or recordings. THOTH databases, watchlists, unrelated preferences and ElevenLabs credentials are not transmitted. THOTH tools execute on the client under that installation's permissions. Review [remote AI security and privacy](remote-ai-security.md) before enabling remote mode.
