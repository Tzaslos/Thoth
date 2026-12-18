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
            if settings.auto_fallback && settings.kokoro_enabled {
                return synthesize_with_fallback(
                    &cloud,
                    || KokoroProvider::new(settings),
                    text,
                    cancellation,
                )
                .await;
            }
            return cloud.synthesize(text, cancellation).await;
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
        let remote = get("assistant_ai_connection_mode").await? == "remote";
        let (remote_endpoint, remote_id) = if remote {
            (
                get("assistant_remote_ai_endpoint").await?,
                Some(get("assistant_remote_ai_client_id").await?),
            )
        } else {
            (endpoint.clone(), None)
        };
        let remote_key = if remote {
            Entry::new("THOTH.Assistant", "remote_gateway_credential")
                .ok()
                .and_then(|entry| entry.get_password().ok())
        } else {
            None
        };
        let provider = get("assistant_tts_provider").await?;
        let enabled = get("assistant_elevenlabs_enabled").await? == "true";
        let consent = get("assistant_elevenlabs_consent").await? == "true";
        let key = Entry::new("THOTH.Assistant", "elevenlabs_api_key")
            .ok()
            .and_then(|entry| entry.get_password().ok());
        Ok(VoiceSettings {
            provider,
            lemonade_endpoint: remote_endpoint,
            remote_client_id: remote_id,
            remote_credential: remote_key,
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

async fn synthesize_with_fallback<T, F>(
    primary: &dyn TtsProvider,
    fallback: F,
    text: &str,
    cancellation: &CancellationToken,
) -> Result<SynthesizedAudio, AppError>
where
    T: TtsProvider,
    F: FnOnce() -> Result<T, AppError>,
{
    match primary.synthesize(text, cancellation).await {
        Ok(audio) => Ok(audio),
        Err(primary_error) if cancellation.is_cancelled() => Err(primary_error),
        Err(primary_error) => match fallback() {
            Err(local_error) => Err(AppError::Collection(format!(
                "Speech provider fallback failed: {}; {}",
                primary_error, local_error
            ))),
            Ok(local) => local
                .synthesize(text, cancellation)
                .await
                .map_err(|local_error| {
                    AppError::Collection(format!(
                        "Speech provider fallback failed: {}; {}",
                        primary_error, local_error
                    ))
                }),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::synthesize_with_fallback;
    use crate::{
        error::AppError,
        voice::provider::{SynthesizedAudio, TtsProvider},
    };
    use async_trait::async_trait;
    use std::sync::{
        atomic::{AtomicBool, Ordering},
        Arc,
    };
    use tokio_util::sync::CancellationToken;

    struct FakeProvider {
        label: &'static str,
        failure: Option<&'static str>,
        called: Arc<AtomicBool>,
    }

    #[async_trait]
    impl TtsProvider for FakeProvider {
        async fn synthesize(
            &self,
            _: &str,
            _: &CancellationToken,
        ) -> Result<SynthesizedAudio, AppError> {
            self.called.store(true, Ordering::SeqCst);
            match self.failure {
                Some(message) => Err(AppError::Collection(message.into())),
                None => Ok(SynthesizedAudio {
                    bytes: vec![1],
                    mime: "audio/wav",
                    provider: self.label,
                    sample_rate: 16_000,
                }),
            }
        }
    }

    fn fake(label: &'static str, failure: Option<&'static str>) -> (FakeProvider, Arc<AtomicBool>) {
        let called = Arc::new(AtomicBool::new(false));
        (
            FakeProvider {
                label,
                failure,
                called: called.clone(),
            },
            called,
        )
    }

    #[tokio::test]
    async fn fallback_is_lazy_and_runs_only_after_cloud_failure() {
        let (cloud, cloud_called) = fake("elevenlabs", None);
        let (local, local_called) = fake("kokoro", None);
        let result =
            synthesize_with_fallback(&cloud, || Ok(local), "hello", &CancellationToken::new())
                .await
                .unwrap();
        assert_eq!(result.provider, "elevenlabs");
        assert!(cloud_called.load(Ordering::SeqCst));
        assert!(!local_called.load(Ordering::SeqCst));
    }

    #[tokio::test]
    async fn fallback_success_supplies_local_audio_after_cloud_failure() {
        let (cloud, _) = fake("elevenlabs", Some("ElevenLabs HTTP 401"));
        let (local, local_called) = fake("kokoro", None);
        let result =
            synthesize_with_fallback(&cloud, || Ok(local), "hello", &CancellationToken::new())
                .await
                .unwrap();
        assert_eq!(result.provider, "kokoro");
        assert!(local_called.load(Ordering::SeqCst));
    }

    #[tokio::test]
    async fn fallback_failure_preserves_both_provider_errors() {
        let (cloud, _) = fake("elevenlabs", Some("ElevenLabs HTTP 401"));
        let (local, _) = fake("kokoro", Some("Kokoro HTTP 503"));
        let error =
            synthesize_with_fallback(&cloud, || Ok(local), "hello", &CancellationToken::new())
                .await
                .unwrap_err()
                .to_string();
        assert!(error.contains("ElevenLabs HTTP 401"));
        assert!(error.contains("Kokoro HTTP 503"));
    }

    #[tokio::test]
    async fn cancellation_does_not_construct_or_run_fallback() {
        let (cloud, _) = fake("elevenlabs", Some("ElevenLabs cancelled"));
        let token = CancellationToken::new();
        token.cancel();
        let constructed = Arc::new(AtomicBool::new(false));
        let flag = constructed.clone();
        let error = synthesize_with_fallback(
            &cloud,
            || {
                flag.store(true, Ordering::SeqCst);
                Ok(fake("kokoro", None).0)
            },
            "hello",
            &token,
        )
        .await
        .unwrap_err()
        .to_string();
        assert!(error.contains("ElevenLabs cancelled"));
        assert!(!constructed.load(Ordering::SeqCst));
    }
}
