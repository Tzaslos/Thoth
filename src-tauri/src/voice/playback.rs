use crate::{db::Database, error::AppError};
use base64::{engine::general_purpose::STANDARD, Engine};
use keyring::Entry;
use serde::Serialize;
use std::{collections::HashMap, sync::Arc};
use tokio::sync::Mutex;
use tokio_util::sync::CancellationToken;

use super::{
    elevenlabs::ElevenLabsProvider,
    kokoro::KokoroProvider,
    provider::{SynthesizedAudio, TtsProvider},
    voice_settings::VoiceSettings,
};

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AudioResponse {
    pub audio_base64: String,
    pub mime_type: String,
    pub provider: String,
    pub sample_rate: u32,
    pub volume: f32,
}

#[derive(Clone)]
pub struct VoiceService {
    database: Database,
    inflight: Arc<Mutex<HashMap<String, CancellationToken>>>,
}

impl VoiceService {
    pub fn new(database: Database) -> Self {
        Self {
            database,
            inflight: Arc::new(Mutex::new(HashMap::new())),
        }
    }

    pub async fn speak(&self, request_id: &str, text: &str) -> Result<AudioResponse, AppError> {
        if request_id.is_empty() || request_id.len() > 128 {
            return Err(AppError::InvalidSetting("invalid speech request ID".into()));
        }
        let cancellation = CancellationToken::new();
        self.inflight
            .lock()
            .await
            .insert(request_id.to_owned(), cancellation.clone());
        let result = self.synthesize(text, &cancellation).await;
        self.inflight.lock().await.remove(request_id);
        let volume = self.settings().await?.volume;
        result.map(|audio| AudioResponse {
            audio_base64: STANDARD.encode(audio.bytes),
            mime_type: audio.mime.into(),
            provider: audio.provider.into(),
            sample_rate: audio.sample_rate,
            volume,
        })
    }

    pub async fn cancel(&self, request_id: &str) -> bool {
        if let Some(token) = self.inflight.lock().await.get(request_id) {
            token.cancel();
            true
        } else {
            false
        }
    }

    pub async fn synthesize(
        &self,
        text: &str,
        cancellation: &CancellationToken,
    ) -> Result<SynthesizedAudio, AppError> {
        if text.trim().is_empty() || text.len() > 10_000 {
            return Err(AppError::InvalidSetting(
                "speech text must contain 1 to 10,000 characters".into(),
            ));
        }
        let settings = self.settings().await?;
        let preference = settings.provider.as_str();
        let use_cloud = preference == "elevenlabs"
            || (preference == "auto" && settings.elevenlabs_enabled && settings.elevenlabs_consent);
        if use_cloud {
            let cloud = ElevenLabsProvider::new(settings.clone())?;
            match cloud.synthesize(text, cancellation).await {
                Ok(audio) => return Ok(audio),
                Err(_) if settings.auto_fallback && settings.kokoro_enabled => {
                    return KokoroProvider::new(settings)?
                        .synthesize(text, cancellation)
                        .await
                }
                Err(error) => return Err(error),
            }
        }
        if preference == "elevenlabs" && !settings.elevenlabs_consent {
            return Err(AppError::InvalidSetting(
                "enable cloud speech and confirm the privacy notice first".into(),
            ));
        }
        if settings.kokoro_enabled {
            KokoroProvider::new(settings)?
                .synthesize(text, cancellation)
                .await
        } else {
            Err(AppError::Collection(
                "speech is unavailable; enable Kokoro or explicitly configure ElevenLabs".into(),
            ))
        }
    }

    async fn settings(&self) -> Result<VoiceSettings, AppError> {
        let get = |key: &'static str| async move {
            Ok::<String, AppError>(self.database.setting(key).await?.unwrap_or_default())
        };
        let endpoint = get("assistant_lemonade_endpoint").await?;
        let provider = get("assistant_tts_provider").await?;
        let enabled = get("assistant_elevenlabs_enabled").await? == "true";
        let consent = get("assistant_elevenlabs_consent").await? == "true";
        let key = Entry::new("THOTH.Assistant", "elevenlabs_api_key")
            .ok()
            .and_then(|entry| entry.get_password().ok());
        Ok(VoiceSettings {
            provider,
            lemonade_endpoint: endpoint,
            elevenlabs_enabled: enabled,
            elevenlabs_consent: consent,
            elevenlabs_voice_id: get("assistant_elevenlabs_voice_id").await?,
            elevenlabs_model_id: get("assistant_elevenlabs_model_id").await?,
            kokoro_enabled: get("assistant_kokoro_enabled").await? == "true",
            kokoro_model_id: get("assistant_kokoro_model_id").await?,
            kokoro_voice: get("assistant_kokoro_voice").await?,
            auto_fallback: get("assistant_auto_fallback").await? == "true",
            speed: get("assistant_speaking_speed")
                .await?
                .parse()
                .unwrap_or(1.0),
            volume: get("assistant_playback_volume")
                .await?
                .parse()
                .unwrap_or(0.8),
            elevenlabs_key: key,
        })
    }
}
