use async_trait::async_trait;
use reqwest::Client;
use serde_json::json;
use tokio_util::sync::CancellationToken;

use super::{
    diagnostics,
    provider::{SynthesizedAudio, TtsProvider},
    voice_settings::VoiceSettings,
};
use crate::error::AppError;

pub struct ElevenLabsProvider {
    client: Client,
    settings: VoiceSettings,
    api_base_url: String,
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
        Self::with_api_base(settings, "https://api.elevenlabs.io")
    }

    fn with_api_base(settings: VoiceSettings, api_base_url: &str) -> Result<Self, AppError> {
        let client = Client::builder()
            .connect_timeout(std::time::Duration::from_secs(5))
            .timeout(std::time::Duration::from_secs(60))
            .no_proxy()
            .build()
            .map_err(|_| {
                AppError::Collection("could not initialize ElevenLabs voice client".into())
            })?;
        Ok(Self {
            client,
            settings,
            api_base_url: api_base_url.trim_end_matches('/').to_owned(),
        })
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
        let url = format!(
            "{}/v1/text-to-speech/{voice}/stream?output_format=mp3_44100_128",
            self.api_base_url
        );
        let request = self.client.post(url).header("xi-api-key", self.settings.elevenlabs_key.as_deref().unwrap_or_default()).json(&json!({"text":text,"model_id":self.settings.elevenlabs_model_id,"voice_settings":{"speed":self.settings.speed,"stability":0.5,"similarity_boost":0.75}}));
        let response = tokio::select! {
            _ = cancellation.cancelled() => return Err(AppError::Collection("ElevenLabs synthesis cancelled (cancelled)".into())),
            result = request.send() => result.map_err(|error| diagnostics::request_error("ElevenLabs", &error))?,
        };
        if !response.status().is_success() {
            let status = response.status();
            let body = response.text().await.unwrap_or_default();
            return Err(diagnostics::http_error("ElevenLabs", status, &body));
        }
        let mut stream = response.bytes_stream();
        use futures_util::StreamExt;
        let mut bytes = Vec::new();
        loop {
            tokio::select! { _ = cancellation.cancelled() => return Err(AppError::Collection("ElevenLabs synthesis cancelled (cancelled)".into())), chunk=stream.next()=>match chunk { Some(Ok(part))=>{ if bytes.len().saturating_add(part.len())>20*1024*1024{return Err(AppError::InvalidSetting("ElevenLabs audio response validation failed: synthesized speech exceeds the 20 MB limit".into()));} bytes.extend_from_slice(&part);},Some(Err(error))=>return Err(diagnostics::request_error("ElevenLabs", &error)),None=>break } }
        }
        if bytes.is_empty() {
            return Err(AppError::Collection(
                "ElevenLabs audio response validation failed: provider returned empty audio".into(),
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

#[cfg(test)]
mod tests {
    use super::ElevenLabsProvider;
    use crate::voice::{provider::TtsProvider, voice_settings::VoiceSettings};
    use std::{
        io::{Read, Write},
        net::TcpListener,
        thread,
    };
    use tokio_util::sync::CancellationToken;

    fn settings() -> VoiceSettings {
        VoiceSettings {
            provider: "elevenlabs".into(),
            lemonade_endpoint: "http://127.0.0.1:13305".into(),
            remote_client_id: None,
            remote_credential: None,
            elevenlabs_enabled: true,
            elevenlabs_consent: true,
            elevenlabs_voice_id: "voice ID unchanged".into(),
            elevenlabs_model_id: "eleven_multilingual_v2".into(),
            kokoro_enabled: true,
            kokoro_model_id: "kokoro-v1".into(),
            kokoro_voice: "af_heart".into(),
            auto_fallback: true,
            speed: 1.0,
            volume: 0.8,
            elevenlabs_key: Some("test-secret-credential".into()),
        }
    }

    fn read_request(socket: &mut std::net::TcpStream) -> String {
        let mut bytes = Vec::new();
        let mut buffer = [0; 4096];
        loop {
            let count = socket.read(&mut buffer).unwrap();
            bytes.extend_from_slice(&buffer[..count]);
            if bytes.windows(4).any(|part| part == b"\r\n\r\n") {
                break;
            }
        }
        String::from_utf8_lossy(&bytes).into_owned()
    }

    #[tokio::test]
    async fn reports_elevenlabs_http_errors_without_leaking_api_credentials() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let server = thread::spawn(move || {
            let (mut socket, _) = listener.accept().unwrap();
            let request = read_request(&mut socket);
            assert!(request.starts_with("POST /v1/text-to-speech/voice+ID+unchanged/stream"));
            assert!(request
                .to_ascii_lowercase()
                .contains("xi-api-key: test-secret-credential"));
            let body = br#"{"message":"account quota exceeded"}"#;
            write!(socket, "HTTP/1.1 401 Unauthorized\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", body.len()).unwrap();
            socket.write_all(body).unwrap();
        });
        let provider =
            ElevenLabsProvider::with_api_base(settings(), &format!("http://{address}")).unwrap();
        let error = provider
            .synthesize("hello", &CancellationToken::new())
            .await
            .unwrap_err()
            .to_string();
        server.join().unwrap();
        assert!(error.contains("ElevenLabs synthesis failed: HTTP 401 (http_api_failure)"));
        assert!(error.contains("account quota exceeded"));
        assert!(!error.contains("test-secret-credential"));
    }
}
