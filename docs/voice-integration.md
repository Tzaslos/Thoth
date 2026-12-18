# Voice integration

## Push-to-talk and Whisper

The microphone is not opened at application launch. The user presses and holds the microphone control; releasing submits the recording, and Cancel discards it. A visual recording indicator and duration counter are shown, with a configurable client-side maximum (default 120 seconds, bounded to 5–300 seconds; the backend setting also validates recording length). Audio is converted to mono PCM16 WAV at 16 kHz and submitted to Lemonade `/v1/audio/transcriptions`. The returned transcript is editable in the normal message field before sending. Temporary audio is deleted after transcription unless retention is explicitly enabled.

## Text to speech

Rust providers implement the same `TtsProvider` interface.

- **Kokoro:** `POST {loopback Lemonade base}/v1/audio/speech`, model `kokoro-v1`, configurable voice and speed. The request is constrained to numeric loopback HTTP.
- **ElevenLabs:** `POST https://api.elevenlabs.io/v1/text-to-speech/{voice_id}/stream?output_format=mp3_44100_128`. The key is sent in `xi-api-key` from Windows Credential Manager. Only the requested response text is submitted. Cloud speech requires an explicit consent setting.
- **Automatic:** Uses consent-enabled ElevenLabs when configured, otherwise Kokoro. If cloud synthesis fails and fallback is enabled, Kokoro handles the response and the interface identifies it as local playback. Provider preference is not rewritten.

Speech generation can be cancelled; playback can be stopped. Starting a new user message stops active speech. Voice provider availability does not gate text chat. Audio is not saved unless the user enables local recording retention.

ElevenLabs usage and failure handling were not live-tested in this implementation because no credential or cloud consent was provided. Kokoro and Whisper were exercised against the installed Lemonade server.
