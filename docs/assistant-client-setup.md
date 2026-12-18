# Assistant setup

1. Install and start Lemonade Server locally. THOTH defaults to `http://127.0.0.1:13305`.
2. Open **Settings → Assistant and voice**, then use **Test connection**. Pick a downloaded model from the Assistant model selector. A selected model's tool support must be explicitly tested before THOTH tools are enabled.
3. Ask a text question from the dedicated Assistant navigation page or open the floating Assistant button. Model output streams as it arrives. Tool results show their THOTH source status, observation time and expandable structured data.
4. To dictate, press and hold the microphone button and release to transcribe. Review or edit the returned text before sending. Cancel discards the recording.
5. To hear a response, use its speaker button. Kokoro works locally through Lemonade. To use ElevenLabs, enter its API key (stored in Windows Credential Manager), set the voice/model, check the cloud privacy consent, then enable the provider.

THOTH does not switch to a hosted LLM if Lemonade is unavailable. Choose a tested model manually in Settings. Lemonade and voice configuration is local to this installation.
