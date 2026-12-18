use async_trait::async_trait;
use reqwest::Client;
use serde_json::json;
use tokio_util::sync::CancellationToken;

use super::{
    provider::{SynthesizedAudio, TtsProvider},
    voice_settings::VoiceSettings,
};
use crate::error::AppError;

pub struct ElevenLabsProvider {
    client: Client,
    settings: VoiceSettings,
}

impl ElevenLabsProvider {
    pub fn new(settings: VoiceSettings) -> Result<Self, AppError> {
        if !settings.elevenlabs_enabled || !settings.elevenlabs_consent {
            return Err(AppError::InvalidSetting(
                "ElevenLabs cloud speech is disabled until explicitly enabled with privacy consent"
                    .into(),
            ));
        }
        if settings
            .elevenlabs_key
            .as_deref()
            .unwrap_or_default()
            .is_empty()
            || settings.elevenlabs_voice_id.trim().is_empty()
        {
            return Err(AppError::InvalidSetting(
                "configure an ElevenLabs key and voice ID first".into(),
            ));
        }
        let client = Client::builder()
            .connect_timeout(std::time::Duration::from_secs(5))
            .timeout(std::time::Duration::from_secs(60))
            .no_proxy()
            .build()
            .map_err(|_| {
                AppError::Collection("could not initialize ElevenLabs voice client".into())
            })?;
        Ok(Self { client, settings })
    }
}

#[async_trait]
impl TtsProvider for ElevenLabsProvider {
    async fn synthesize(
        &self,
        text: &str,
        cancellation: &CancellationToken,
    ) -> Result<SynthesizedAudio, AppError> {
        let voice =
            url::form_urlencoded::byte_serialize(self.settings.elevenlabs_voice_id.as_bytes())
                .collect::<String>();
        let url = format!("https://api.elevenlabs.io/v1/text-to-speech/{voice}/stream?output_format=mp3_44100_128");
        let request = self.client.post(url).header("xi-api-key", self.settings.elevenlabs_key.as_deref().unwrap_or_default()).json(&json!({"text":text,"model_id":self.settings.elevenlabs_model_id,"voice_settings":{"speed":self.settings.speed,"stability":0.5,"similarity_boost":0.75}}));
        let response = tokio::select! { _ = cancellation.cancelled() => return Err(AppError::Collection("voice synthesis was cancelled".into())), result = request.send() => result.map_err(|_| AppError::Collection("could not connect to ElevenLabs voice service".into()))? };
        if !response.status().is_success() {
            return Err(AppError::Collection(format!(
                "ElevenLabs voice service returned HTTP {}",
                response.status()
            )));
        }
        let mut stream = response.bytes_stream();
        use futures_util::StreamExt;
        let mut bytes = Vec::new();
        loop {
            tokio::select! { _ = cancellation.cancelled() => return Err(AppError::Collection("voice synthesis was cancelled".into())), chunk=stream.next()=>match chunk { Some(Ok(part))=>{ if bytes.len().saturating_add(part.len())>20*1024*1024{return Err(AppError::InvalidSetting("synthesized speech exceeds the 20 MB limit".into()));} bytes.extend_from_slice(&part);},Some(Err(_))=>return Err(AppError::Collection("ElevenLabs audio stream failed".into())),None=>break } }
        }
        if bytes.is_empty() {
            return Err(AppError::Collection(
                "ElevenLabs returned empty audio".into(),
            ));
        }
        Ok(SynthesizedAudio {
            bytes,
            mime: "audio/mpeg",
            provider: "elevenlabs",
            sample_rate: 44_100,
        })
    }
}
