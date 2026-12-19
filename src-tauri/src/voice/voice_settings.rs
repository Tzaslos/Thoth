use serde::Serialize;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct VoiceSettings {
    pub provider: String,
    pub lemonade_endpoint: String,
    pub remote_client_id: Option<String>,
    pub remote_credential: Option<String>,
    pub elevenlabs_enabled: bool,
    pub elevenlabs_consent: bool,
    pub elevenlabs_voice_id: String,
    pub elevenlabs_model_id: String,
    pub kokoro_enabled: bool,
    pub kokoro_model_id: String,
    pub kokoro_voice: String,
    pub auto_fallback: bool,
    pub speed: f32,
    pub volume: f32,
    pub elevenlabs_key: Option<String>,
}
