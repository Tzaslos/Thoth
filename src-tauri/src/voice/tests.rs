#[test]
fn cloud_voice_requires_explicit_consent_and_credentials() {
    use super::{elevenlabs::ElevenLabsProvider, voice_settings::VoiceSettings};
    let settings = VoiceSettings {
        provider: "elevenlabs".into(),
        lemonade_endpoint: "http://127.0.0.1:13305".into(),
        remote_client_id: None,
        remote_credential: None,
        elevenlabs_enabled: true,
        elevenlabs_consent: false,
        elevenlabs_voice_id: "voice".into(),
        elevenlabs_model_id: "eleven_multilingual_v2".into(),
        kokoro_enabled: true,
        kokoro_model_id: "test-tts".into(),
        kokoro_voice: "af_heart".into(),
        auto_fallback: true,
        speed: 1.0,
        volume: 0.8,
        elevenlabs_key: Some("secret".into()),
    };
    assert!(ElevenLabsProvider::new(settings).is_err());
}
