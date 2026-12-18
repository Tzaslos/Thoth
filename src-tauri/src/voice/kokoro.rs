use async_trait::async_trait;
use reqwest::Client;
use serde_json::json;
use tokio_util::sync::CancellationToken;
use url::Url;

use super::{
    provider::{SynthesizedAudio, TtsProvider},
    voice_settings::VoiceSettings,
};
use crate::error::AppError;

pub struct KokoroProvider {
    client: Client,
    settings: VoiceSettings,
}

impl KokoroProvider {
    pub fn new(settings: VoiceSettings) -> Result<Self, AppError> {
        let base = Url::parse(&settings.lemonade_endpoint)
            .map_err(|_| AppError::InvalidSetting("invalid Lemonade endpoint".into()))?;
        if base.scheme() != "http"
            || !base
                .host_str()
                .and_then(|h| h.parse::<std::net::IpAddr>().ok())
                .is_some_and(|ip| ip.is_loopback())
            || base.username() != ""
            || base.password().is_some()
            || base.query().is_some()
            || base.fragment().is_some()
            || !matches!(base.path(), "" | "/")
        {
            return Err(AppError::InvalidSetting(
                "Kokoro must use a plain HTTP Lemonade loopback IP endpoint".into(),
            ));
        }
        let client = Client::builder()
            .connect_timeout(std::time::Duration::from_secs(5))
            .timeout(std::time::Duration::from_secs(60))
            .no_proxy()
            .build()
            .map_err(|_| AppError::Collection("could not initialize Kokoro voice client".into()))?;
        Ok(Self { client, settings })
    }
}

#[async_trait]
impl TtsProvider for KokoroProvider {
    async fn synthesize(
        &self,
        text: &str,
        cancellation: &CancellationToken,
    ) -> Result<SynthesizedAudio, AppError> {
        if !self.settings.kokoro_enabled {
            return Err(AppError::InvalidSetting(
                "local Kokoro speech is disabled".into(),
            ));
        }
        let url = format!(
            "{}/v1/audio/speech",
            self.settings.lemonade_endpoint.trim_end_matches('/')
        );
        let request=self.client.post(url).json(&json!({"model":self.settings.kokoro_model_id,"input":text,"voice":self.settings.kokoro_voice,"speed":self.settings.speed,"response_format":"wav"}));
        let response = tokio::select! {_ = cancellation.cancelled()=>return Err(AppError::Collection("voice synthesis was cancelled".into())),result=request.send()=>result.map_err(|_|AppError::Collection("could not connect to local Kokoro".into()))?};
        if !response.status().is_success() {
            return Err(AppError::Collection(format!(
                "Local text-to-speech returned HTTP {}",
                response.status()
            )));
        }
        let bytes = response.bytes().await.map_err(|_| {
            AppError::Collection("local text-to-speech audio response failed".into())
        })?;
        if bytes.is_empty() || bytes.len() > 20 * 1024 * 1024 {
            return Err(AppError::Collection(
                "local text-to-speech returned empty or oversized audio".into(),
            ));
        }
        Ok(SynthesizedAudio {
            bytes: bytes.to_vec(),
            mime: "audio/wav",
            provider: "kokoro",
            sample_rate: 24_000,
        })
    }
}
