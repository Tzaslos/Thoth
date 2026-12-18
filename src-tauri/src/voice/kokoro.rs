use async_trait::async_trait;
use reqwest::Client;
use serde_json::json;
use tokio_util::sync::CancellationToken;
use url::Url;

use super::{
    diagnostics,
    provider::{SynthesizedAudio, TtsProvider},
    voice_settings::VoiceSettings,
};
use crate::error::AppError;

fn normalized_wav_response(bytes: &[u8]) -> Option<Vec<u8>> {
    if bytes.len() < 20 || &bytes[0..4] != b"RIFF" || &bytes[8..12] != b"WAVE" {
        return None;
    }
    let declared_size = u32::from_le_bytes([bytes[4], bytes[5], bytes[6], bytes[7]]) as usize;
    let container_end = if declared_size == u32::MAX as usize {
        bytes.len()
    } else {
        declared_size.checked_add(8)?
    };
    if !(12..=bytes.len()).contains(&container_end) {
        return None;
    }

    let mut offset = 12usize;
    let mut has_format = false;
    let mut has_audio = false;
    let mut data_size_offset = None;
    let mut normalized_data_size = 0u32;
    while offset < container_end {
        let header_end = offset.checked_add(8)?;
        if header_end > container_end {
            return None;
        }
        let declared_chunk_size = u32::from_le_bytes([
            bytes[offset + 4],
            bytes[offset + 5],
            bytes[offset + 6],
            bytes[offset + 7],
        ]) as usize;
        let chunk_size =
            if &bytes[offset..offset + 4] == b"data" && declared_chunk_size == u32::MAX as usize {
                container_end.checked_sub(header_end)?
            } else {
                declared_chunk_size
            };
        let chunk_end = header_end.checked_add(chunk_size)?;
        if chunk_end > container_end {
            return None;
        }
        has_format |= &bytes[offset..offset + 4] == b"fmt " && chunk_size >= 16;
        if &bytes[offset..offset + 4] == b"data" && chunk_size > 0 {
            has_audio = true;
            data_size_offset = Some(offset + 4);
            normalized_data_size = u32::try_from(chunk_size).ok()?;
        }
        let next = chunk_end.checked_add(chunk_size & 1)?;
        if next > container_end {
            return None;
        }
        offset = next;
    }
    if offset != container_end || !has_format || !has_audio {
        return None;
    }
    let mut normalized = bytes[..container_end].to_vec();
    let riff_size = u32::try_from(container_end.checked_sub(8)?).ok()?;
    normalized[4..8].copy_from_slice(&riff_size.to_le_bytes());
    let data_offset = data_size_offset?;
    normalized[data_offset..data_offset + 4].copy_from_slice(&normalized_data_size.to_le_bytes());
    Some(normalized)
}

pub struct KokoroProvider {
    client: Client,
    settings: VoiceSettings,
}

impl KokoroProvider {
    pub fn new(settings: VoiceSettings) -> Result<Self, AppError> {
        let base = Url::parse(&settings.lemonade_endpoint)
            .map_err(|_| AppError::InvalidSetting("invalid Lemonade endpoint".into()))?;
        let is_remote = base.scheme() == "https";
        if !(is_remote
            || (base.scheme() == "http"
                && base
                    .host_str()
                    .and_then(|h| h.parse::<std::net::IpAddr>().ok())
                    .is_some_and(|ip| ip.is_loopback())))
            || base.username() != ""
            || base.password().is_some()
            || base.query().is_some()
            || base.fragment().is_some()
            || !matches!(base.path(), "" | "/")
        {
            return Err(AppError::InvalidSetting(
                "Kokoro must use local Lemonade loopback HTTP or a verified remote HTTPS gateway"
                    .into(),
            ));
        }
        if is_remote
            && (settings
                .remote_client_id
                .as_deref()
                .is_none_or(str::is_empty)
                || settings
                    .remote_credential
                    .as_deref()
                    .is_none_or(str::is_empty))
        {
            return Err(AppError::InvalidSetting(
                "remote AI client ID and credential are required".into(),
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
        let mut request=self.client.post(url).json(&json!({"model":self.settings.kokoro_model_id,"input":text,"voice":self.settings.kokoro_voice,"speed":self.settings.speed,"response_format":"wav"}));
        if let Some(key) = self.settings.remote_credential.as_deref() {
            request = request
                .header(
                    "X-Thoth-Client-ID",
                    self.settings
                        .remote_client_id
                        .as_deref()
                        .unwrap_or_default(),
                )
                .bearer_auth(key);
        }
        let response = tokio::select! {
            _ = cancellation.cancelled() => return Err(AppError::Collection("Kokoro synthesis cancelled (cancelled)".into())),
            result = request.send() => result.map_err(|error| diagnostics::request_error("Kokoro", &error))?,
        };
        if !response.status().is_success() {
            let status = response.status();
            let body = response.text().await.unwrap_or_default();
            return Err(diagnostics::http_error("Kokoro", status, &body));
        }
        let bytes = response
            .bytes()
            .await
            .map_err(|error| diagnostics::request_error("Kokoro", &error))?;
        if bytes.is_empty() || bytes.len() > 20 * 1024 * 1024 {
            return Err(AppError::Collection(
                "Kokoro audio response validation failed (audio_response_validation): empty or oversized audio".into(),
            ));
        }
        let Some(normalized_bytes) = normalized_wav_response(&bytes) else {
            return Err(AppError::Collection(
                "Kokoro audio response validation failed (audio_response_validation): invalid RIFF/WAVE data".into(),
            ));
        };
        Ok(SynthesizedAudio {
            bytes: normalized_bytes,
            mime: "audio/wav",
            provider: "kokoro",
            sample_rate: 24_000,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::{normalized_wav_response, KokoroProvider};
    use crate::voice::{provider::TtsProvider, voice_settings::VoiceSettings};
    use serde_json::Value;
    use std::{
        io::{Read, Write},
        net::TcpListener,
        thread,
    };
    use tokio_util::sync::CancellationToken;

    fn settings(endpoint: String) -> VoiceSettings {
        VoiceSettings {
            provider: "kokoro".into(),
            lemonade_endpoint: endpoint,
            remote_client_id: None,
            remote_credential: None,
            elevenlabs_enabled: false,
            elevenlabs_consent: false,
            elevenlabs_voice_id: String::new(),
            elevenlabs_model_id: String::new(),
            kokoro_enabled: true,
            kokoro_model_id: "kokoro-selected".into(),
            kokoro_voice: "voice/id with spaces".into(),
            auto_fallback: true,
            speed: 1.0,
            volume: 0.8,
            elevenlabs_key: None,
        }
    }

    fn receive_request(socket: &mut std::net::TcpStream) -> Vec<u8> {
        let mut bytes = Vec::new();
        let mut buffer = [0; 4096];
        let header_end = loop {
            let count = socket.read(&mut buffer).unwrap();
            bytes.extend_from_slice(&buffer[..count]);
            if let Some(index) = bytes.windows(4).position(|part| part == b"\r\n\r\n") {
                break index + 4;
            }
        };
        let header = String::from_utf8_lossy(&bytes[..header_end]);
        let content_length = header
            .lines()
            .find_map(|line| {
                let (key, value) = line.split_once(':')?;
                key.eq_ignore_ascii_case("content-length")
                    .then(|| value.trim().parse::<usize>().ok())
                    .flatten()
            })
            .unwrap_or(0);
        while bytes.len() < header_end + content_length {
            let count = socket.read(&mut buffer).unwrap();
            bytes.extend_from_slice(&buffer[..count]);
        }
        bytes
    }

    fn response(status: &str, body: &[u8]) -> String {
        format!("HTTP/1.1 {status}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}", body.len(), String::from_utf8_lossy(body))
    }

    fn wav() -> Vec<u8> {
        let mut wav = vec![0; 46];
        wav[..4].copy_from_slice(b"RIFF");
        wav[4..8].copy_from_slice(&38u32.to_le_bytes());
        wav[8..12].copy_from_slice(b"WAVE");
        wav[12..16].copy_from_slice(b"fmt ");
        wav[16..20].copy_from_slice(&16u32.to_le_bytes());
        wav[20..22].copy_from_slice(&1u16.to_le_bytes());
        wav[22..24].copy_from_slice(&1u16.to_le_bytes());
        wav[24..28].copy_from_slice(&24_000u32.to_le_bytes());
        wav[28..32].copy_from_slice(&48_000u32.to_le_bytes());
        wav[32..34].copy_from_slice(&2u16.to_le_bytes());
        wav[34..36].copy_from_slice(&16u16.to_le_bytes());
        wav[36..40].copy_from_slice(b"data");
        wav[40..44].copy_from_slice(&2u32.to_le_bytes());
        wav
    }

    #[test]
    fn accepts_a_complete_wav_container_with_trailing_transport_bytes() {
        let mut response = wav();
        response.extend_from_slice(b"tail");
        assert_eq!(normalized_wav_response(&response), Some(wav()));

        let mut streaming_style = wav();
        streaming_style[4..8].copy_from_slice(&u32::MAX.to_le_bytes());
        streaming_style[40..44].copy_from_slice(&u32::MAX.to_le_bytes());
        assert_eq!(normalized_wav_response(&streaming_style), Some(wav()));

        let mut truncated = wav();
        truncated[40..44].copy_from_slice(&64u32.to_le_bytes());
        assert_eq!(normalized_wav_response(&truncated), None);
    }

    #[tokio::test]
    async fn sends_selected_model_and_exact_voice_identifier_to_lemonade() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let mut body = wav();
        body[4..8].copy_from_slice(&u32::MAX.to_le_bytes());
        body[40..44].copy_from_slice(&u32::MAX.to_le_bytes());
        let server = thread::spawn(move || {
            let (mut socket, _) = listener.accept().unwrap();
            let request = receive_request(&mut socket);
            let split = request
                .windows(4)
                .position(|part| part == b"\r\n\r\n")
                .unwrap()
                + 4;
            assert!(String::from_utf8_lossy(&request[..split])
                .starts_with("POST /v1/audio/speech HTTP/1.1"));
            let payload: Value = serde_json::from_slice(&request[split..]).unwrap();
            assert_eq!(payload["model"], "kokoro-selected");
            assert_eq!(payload["voice"], "voice/id with spaces");
            let header = format!("HTTP/1.1 200 OK\r\nContent-Type: audio/wav\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", body.len());
            socket.write_all(header.as_bytes()).unwrap();
            socket.write_all(&body).unwrap();
        });
        let provider = KokoroProvider::new(settings(format!("http://{address}"))).unwrap();
        let result = provider
            .synthesize("hello", &CancellationToken::new())
            .await
            .unwrap();
        server.join().unwrap();
        assert_eq!(result.provider, "kokoro");
        assert_eq!(result.bytes, wav());
    }

    #[tokio::test]
    async fn reports_kokoro_http_status_provider_classification_and_message() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let server = thread::spawn(move || {
            let (mut socket, _) = listener.accept().unwrap();
            let _ = receive_request(&mut socket);
            socket
                .write_all(
                    response(
                        "503 Service Unavailable",
                        br#"{"error":{"message":"NPU backend device removed"}}"#,
                    )
                    .as_bytes(),
                )
                .unwrap();
        });
        let provider = KokoroProvider::new(settings(format!("http://{address}"))).unwrap();
        let error = provider
            .synthesize("hello", &CancellationToken::new())
            .await
            .unwrap_err()
            .to_string();
        server.join().unwrap();
        assert!(error.contains("Kokoro synthesis failed: HTTP 503 (device_removed)"));
        assert!(error.contains("NPU backend device removed"));
    }

    #[tokio::test]
    async fn cancellation_interrupts_a_pending_kokoro_request() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let server = thread::spawn(move || {
            let (mut socket, _) = listener.accept().unwrap();
            let _ = receive_request(&mut socket);
            thread::sleep(std::time::Duration::from_millis(200));
        });
        let provider = KokoroProvider::new(settings(format!("http://{address}"))).unwrap();
        let cancellation = CancellationToken::new();
        let cancel = cancellation.clone();
        tokio::spawn(async move {
            tokio::time::sleep(std::time::Duration::from_millis(20)).await;
            cancel.cancel();
        });
        let error = provider
            .synthesize("hello", &cancellation)
            .await
            .unwrap_err()
            .to_string();
        server.join().unwrap();
        assert!(error.contains("cancelled"));
    }
}
