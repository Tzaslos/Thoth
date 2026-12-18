use std::{collections::BTreeMap, net::IpAddr, time::Duration};

use futures_util::StreamExt;
use reqwest::{header, Client, Response, Url};
use serde_json::{json, Value};
use tokio_util::sync::CancellationToken;

use crate::error::AppError;

#[derive(Clone)]
pub(super) struct LemonadeClient {
    http: Client,
}

#[derive(Debug, Clone)]
pub(super) struct ToolCall {
    pub id: String,
    pub name: String,
    pub arguments: String,
}

#[derive(Debug, Default)]
pub(super) struct CompletionTurn {
    pub content: String,
    pub tool_calls: Vec<ToolCall>,
    pub finish_reason: Option<String>,
}

impl LemonadeClient {
    pub fn new() -> Result<Self, AppError> {
        let http = Client::builder()
            .connect_timeout(Duration::from_secs(5))
            .timeout(Duration::from_secs(120))
            .no_proxy()
            .build()
            .map_err(|_| AppError::Collection("could not initialize local AI connection".into()))?;
        Ok(Self { http })
    }

    pub async fn models(&self, endpoint: &str, api_key: Option<&str>) -> Result<Value, AppError> {
        self.get_json(endpoint, "/v1/models", api_key).await
    }

    pub async fn model(
        &self,
        endpoint: &str,
        model: &str,
        api_key: Option<&str>,
    ) -> Result<Value, AppError> {
        self.get_model_json(endpoint, model, "", api_key).await
    }

    pub async fn model_options(
        &self,
        endpoint: &str,
        model: &str,
        api_key: Option<&str>,
    ) -> Result<Value, AppError> {
        self.get_model_json(endpoint, model, "/options", api_key)
            .await
    }

    pub async fn health(&self, endpoint: &str, api_key: Option<&str>) -> Result<Value, AppError> {
        self.get_json(endpoint, "/api/v1/health", api_key).await
    }

    pub async fn transcribe_wav(
        &self,
        endpoint: &str,
        model: &str,
        language: &str,
        wav: Vec<u8>,
        api_key: Option<&str>,
        cancellation: &CancellationToken,
    ) -> Result<String, AppError> {
        let boundary = format!("THOTH-{}", uuid::Uuid::new_v4().simple());
        let mut body = Vec::with_capacity(wav.len().saturating_add(512));
        append_form_field(&mut body, &boundary, "model", model.as_bytes());
        if language != "auto" {
            append_form_field(&mut body, &boundary, "language", language.as_bytes());
        }
        body.extend_from_slice(format!("--{boundary}\r\nContent-Disposition: form-data; name=\"file\"; filename=\"push-to-talk.wav\"\r\nContent-Type: audio/wav\r\n\r\n").as_bytes());
        body.extend_from_slice(&wav);
        body.extend_from_slice(format!("\r\n--{boundary}--\r\n").as_bytes());
        let mut request = self
            .http
            .post(api_url(endpoint, "/v1/audio/transcriptions")?)
            .header(
                header::CONTENT_TYPE,
                format!("multipart/form-data; boundary={boundary}"),
            )
            .body(body);
        request = apply_auth(request, api_key);
        let response = tokio::select! {
            _ = cancellation.cancelled() => return Err(cancelled_error()),
            result = request.send() => result.map_err(|error| {
                if error.is_timeout() {
                    AppError::Collection("Whisper transcription timed out (timeout)".into())
                } else {
                    AppError::Collection("Whisper transcription service unavailable (server_unavailable)".into())
                }
            })?,
        };
        let status = response.status();
        let bytes = tokio::select! {
            _ = cancellation.cancelled() => return Err(cancelled_error()),
            result = response.bytes() => result.map_err(|error| {
                if error.is_timeout() {
                    AppError::Collection("Whisper transcription timed out (timeout)".into())
                } else {
                    AppError::Collection("Whisper returned an incomplete API response (http_api_failure)".into())
                }
            })?,
        };
        if !status.is_success() {
            return Err(crate::voice::diagnostics::api_failure(
                "Whisper",
                "transcription",
                status,
                &String::from_utf8_lossy(&bytes),
            ));
        }
        let body: Value = serde_json::from_slice(&bytes).map_err(|_| {
            AppError::Collection(
                "Whisper returned an invalid API response (http_api_failure)".into(),
            )
        })?;
        if body.get("error").is_some() {
            return Err(crate::voice::diagnostics::api_failure(
                "Whisper",
                "transcription",
                status,
                &String::from_utf8_lossy(&bytes),
            ));
        }
        body.get("text")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|text| !text.is_empty())
            .map(str::to_owned)
            .ok_or_else(|| AppError::Collection("Whisper returned empty transcription text".into()))
    }

    pub async fn get_json(
        &self,
        endpoint: &str,
        path: &str,
        api_key: Option<&str>,
    ) -> Result<Value, AppError> {
        let url = api_url(endpoint, path)?;
        let mut request = self.http.get(url);
        request = apply_auth(request, api_key);
        let response = request.send().await.map_err(connection_error)?;
        response_json(response).await
    }

    pub async fn probe_tool_calling(
        &self,
        endpoint: &str,
        model: &str,
        api_key: Option<&str>,
    ) -> Result<bool, AppError> {
        let body = json!({
            "model": model,
            "messages": [
                {"role":"system","content":"Call the provided function once with an empty JSON object. Do not answer in prose."},
                {"role":"user","content":"Invoke the probe function now."}
            ],
            "tools": [{"type":"function","function":{"name":"thoth_tool_probe","description":"A harmless compatibility check; this function has no side effects.","parameters":{"type":"object","properties":{},"additionalProperties":false}}}],
            "tool_choice":"required",
            "temperature":0,
            "max_tokens":64,
            "stream":false
        });
        let response = self
            .post_json(endpoint, "/v1/chat/completions", body, api_key)
            .await?;
        let calls = response
            .pointer("/choices/0/message/tool_calls")
            .and_then(Value::as_array);
        let Some(calls) = calls else {
            return Ok(false);
        };
        Ok(calls.len() == 1
            && calls[0].pointer("/function/name").and_then(Value::as_str)
                == Some("thoth_tool_probe")
            && calls[0]
                .pointer("/function/arguments")
                .and_then(Value::as_str)
                .and_then(|raw| serde_json::from_str::<Value>(raw).ok())
                .is_some_and(|arguments| arguments.is_object()))
    }

    pub async fn chat_stream<F>(
        &self,
        endpoint: &str,
        model: &str,
        messages: &[Value],
        tools: Option<&[Value]>,
        temperature: f32,
        max_tokens: u32,
        api_key: Option<&str>,
        cancellation: &CancellationToken,
        mut on_delta: F,
    ) -> Result<CompletionTurn, AppError>
    where
        F: FnMut(String),
    {
        let mut body = json!({
            "model": model,
            "messages": messages,
            "temperature": temperature.clamp(0.0, 2.0),
            "max_tokens": max_tokens.clamp(1, 8192),
            "stream": true,
            "enable_thinking": false
        });
        if let Some(tools) = tools {
            body["tools"] = json!(tools);
            body["tool_choice"] = json!("auto");
        }
        let mut request = self
            .http
            .post(api_url(endpoint, "/v1/chat/completions")?)
            .header(header::ACCEPT, "text/event-stream")
            .json(&body);
        request = apply_auth(request, api_key);
        let response = tokio::select! {
            _ = cancellation.cancelled() => return Err(cancelled_error()),
            result = request.send() => result.map_err(connection_error)?,
        };
        let mut stream = response_stream(response).await?.bytes_stream();
        let mut turn = CompletionTurn::default();
        let mut calls = BTreeMap::<usize, ToolCall>::new();
        let mut carry = Vec::<u8>::new();
        let mut total_stream_bytes = 0usize;
        loop {
            let next = tokio::select! {
                _ = cancellation.cancelled() => return Err(cancelled_error()),
                next = stream.next() => next,
            };
            let Some(chunk) = next else { break };
            let chunk = chunk
                .map_err(|_| AppError::Collection("local AI response stream failed".into()))?;
            total_stream_bytes = total_stream_bytes.saturating_add(chunk.len());
            if total_stream_bytes > 8 * 1024 * 1024 {
                return Err(AppError::Collection(
                    "local AI response exceeded the 8 MB turn limit".into(),
                ));
            }
            carry.extend_from_slice(&chunk);
            if carry.len() > 512 * 1024 {
                return Err(AppError::Collection(
                    "local AI sent an oversized streaming event".into(),
                ));
            }
            let mut done = false;
            while let Some(newline) = carry.iter().position(|byte| *byte == b'\n') {
                let mut line = carry.drain(..=newline).collect::<Vec<_>>();
                if line.last() == Some(&b'\n') {
                    line.pop();
                }
                if line.last() == Some(&b'\r') {
                    line.pop();
                }
                let line = String::from_utf8_lossy(&line);
                let Some(payload) = line.strip_prefix("data:").map(str::trim) else {
                    continue;
                };
                if payload == "[DONE]" {
                    done = true;
                    break;
                }
                let Ok(event) = serde_json::from_str::<Value>(payload) else {
                    continue;
                };
                if let Some(choice) = event.pointer("/choices/0") {
                    if let Some(reason) = choice.get("finish_reason").and_then(Value::as_str) {
                        turn.finish_reason = Some(reason.to_owned());
                    }
                    if let Some(content) = choice.pointer("/delta/content") {
                        if let Some(text) = content.as_str() {
                            if !text.is_empty() {
                                turn.content.push_str(text);
                                on_delta(text.to_owned());
                            }
                        }
                    }
                    if let Some(parts) = choice
                        .pointer("/delta/tool_calls")
                        .and_then(Value::as_array)
                    {
                        for part in parts {
                            let index =
                                part.get("index").and_then(Value::as_u64).unwrap_or(0) as usize;
                            let call = calls.entry(index).or_insert_with(|| ToolCall {
                                id: String::new(),
                                name: String::new(),
                                arguments: String::new(),
                            });
                            if let Some(id) = part.get("id").and_then(Value::as_str) {
                                call.id.push_str(id);
                            }
                            if let Some(name) =
                                part.pointer("/function/name").and_then(Value::as_str)
                            {
                                call.name.push_str(name);
                            }
                            if let Some(arguments) =
                                part.pointer("/function/arguments").and_then(Value::as_str)
                            {
                                call.arguments.push_str(arguments);
                            }
                        }
                    }
                }
                if let Some(error) = event.get("error") {
                    return Err(AppError::Collection(format_provider_error(error)));
                }
            }
            if done {
                break;
            }
            if turn.finish_reason.as_deref() == Some("stop")
                || turn.finish_reason.as_deref() == Some("tool_calls")
            {
                // The stream's terminal marker is consumed on the next iteration; keep parsing
                // the current buffer so the full function arguments are retained.
            }
        }
        if !carry.is_empty() {
            carry.clear();
        }
        turn.tool_calls = calls.into_values().collect();
        Ok(turn)
    }

    async fn post_json(
        &self,
        endpoint: &str,
        path: &str,
        body: Value,
        api_key: Option<&str>,
    ) -> Result<Value, AppError> {
        let mut request = self.http.post(api_url(endpoint, path)?).json(&body);
        request = apply_auth(request, api_key);
        let response = request.send().await.map_err(connection_error)?;
        response_json(response).await
    }

    async fn get_model_json(
        &self,
        endpoint: &str,
        model: &str,
        suffix: &str,
        api_key: Option<&str>,
    ) -> Result<Value, AppError> {
        let mut url = api_url(endpoint, "/v1/models")?;
        {
            let mut segments = url
                .path_segments_mut()
                .map_err(|_| AppError::InvalidSetting("invalid Lemonade endpoint URL".into()))?;
            segments.pop_if_empty().push(model);
            if !suffix.is_empty() {
                for part in suffix.trim_matches('/').split('/') {
                    segments.push(part);
                }
            }
        }
        let mut request = self.http.get(url);
        request = apply_auth(request, api_key);
        let response = request.send().await.map_err(connection_error)?;
        response_json(response).await
    }
}

fn format_provider_error(error: &Value) -> String {
    let detail = error
        .get("message")
        .and_then(Value::as_str)
        .or_else(|| error.as_str())
        .map(str::trim)
        .filter(|message| !message.is_empty());
    match detail {
        Some(message) => {
            let truncated = message.chars().take(400).collect::<String>();
            format!("local AI streaming error: {truncated}")
        }
        None => "local AI returned an error during streaming (no provider message)".into(),
    }
}

pub(super) fn validate_endpoint(endpoint: &str) -> Result<(), AppError> {
    let url = Url::parse(endpoint.trim_end_matches('/'))
        .map_err(|_| AppError::InvalidSetting("invalid Lemonade endpoint URL".into()))?;
    let host = url.host_str().unwrap_or_default().trim_matches(['[', ']']);
    if url.scheme() != "http"
        || !host
            .parse::<IpAddr>()
            .is_ok_and(|address| address.is_loopback())
        || url.username() != ""
        || url.password().is_some()
        || url.query().is_some()
        || url.fragment().is_some()
        || !matches!(url.path(), "" | "/")
    {
        return Err(AppError::InvalidSetting(
            "Lemonade endpoint must be a plain HTTP loopback IP address with no path or credentials".into(),
        ));
    }
    Ok(())
}

pub(super) fn validate_remote_endpoint(endpoint: &str) -> Result<(), AppError> {
    let base = Url::parse(endpoint.trim_end_matches('/'))
        .map_err(|_| AppError::InvalidSetting("invalid remote AI host URL".into()))?;
    if base.scheme() != "https"
        || base.host_str().is_none()
        || base.username() != ""
        || base.password().is_some()
        || base.query().is_some()
        || base.fragment().is_some()
        || !matches!(base.path(), "" | "/")
    {
        return Err(AppError::InvalidSetting(
            "remote AI host must be a valid HTTPS origin without credentials, path, query, or fragment".into(),
        ));
    }
    Ok(())
}

fn api_url(endpoint: &str, path: &str) -> Result<Url, AppError> {
    let base = Url::parse(endpoint.trim_end_matches('/'))
        .map_err(|_| AppError::InvalidSetting("invalid Lemonade endpoint URL".into()))?;
    let host = base.host_str().unwrap_or_default().trim_matches(['[', ']']);
    let loopback = host
        .parse::<IpAddr>()
        .is_ok_and(|address| address.is_loopback());
    if !((base.scheme() == "http" && loopback) || base.scheme() == "https")
        || base.username() != ""
        || base.password().is_some()
        || base.query().is_some()
        || base.fragment().is_some()
        || !matches!(base.path(), "" | "/")
    {
        return Err(AppError::InvalidSetting(
            "Lemonade endpoint must be a plain HTTP loopback IP address with no path or credentials".into(),
        ));
    }
    let mut url = base;
    url.set_path(path);
    Ok(url)
}

fn append_form_field(body: &mut Vec<u8>, boundary: &str, name: &str, value: &[u8]) {
    body.extend_from_slice(
        format!("--{boundary}\r\nContent-Disposition: form-data; name=\"{name}\"\r\n\r\n")
            .as_bytes(),
    );
    body.extend_from_slice(value);
    body.extend_from_slice(b"\r\n");
}

async fn response_stream(response: Response) -> Result<reqwest::Response, AppError> {
    if !response.status().is_success() {
        let status = response.status();
        let body = response.text().await.unwrap_or_default();
        let safe = body.chars().take(500).collect::<String>();
        return Err(AppError::Collection(format!(
            "local AI returned HTTP {status}: {safe}"
        )));
    }
    Ok(response)
}

async fn response_json(response: Response) -> Result<Value, AppError> {
    let response = response_stream(response).await?;
    response
        .json()
        .await
        .map_err(|_| AppError::Collection("local AI returned an invalid response".into()))
}

fn connection_error(_: reqwest::Error) -> AppError {
    AppError::Collection("could not connect to Lemonade on the configured loopback endpoint".into())
}

fn cancelled_error() -> AppError {
    AppError::Collection("assistant request was cancelled".into())
}

fn apply_auth(
    mut request: reqwest::RequestBuilder,
    credential: Option<&str>,
) -> reqwest::RequestBuilder {
    let Some(credential) = credential.filter(|value| !value.is_empty()) else {
        return request;
    };
    if let Some(remote) = credential.strip_prefix("thoth-remote:") {
        if let Some((client_id, token)) = remote.split_once(':') {
            request = request
                .header("X-Thoth-Client-ID", client_id)
                .bearer_auth(token);
            return request;
        }
    }
    request.bearer_auth(credential)
}

#[cfg(test)]
mod tests {
    use super::{
        format_provider_error, validate_endpoint, validate_remote_endpoint, LemonadeClient,
    };
    use serde_json::json;

    #[test]
    fn local_and_remote_endpoint_rules_remain_separate() {
        assert!(validate_endpoint("http://127.0.0.1:13305").is_ok());
        assert!(validate_endpoint("https://example.ts.net").is_err());
        assert!(validate_remote_endpoint("https://example.ts.net").is_ok());
        assert!(validate_remote_endpoint("http://example.ts.net").is_err());
        assert!(validate_remote_endpoint("https://user:secret@example.ts.net").is_err());
        assert!(validate_remote_endpoint("https://example.ts.net/path").is_err());
    }

    #[test]
    fn streaming_error_includes_bounded_provider_message() {
        let error = format_provider_error(&json!({"message":"model backend is unavailable"}));
        assert_eq!(
            error,
            "local AI streaming error: model backend is unavailable"
        );
    }

    #[test]
    fn streaming_error_without_message_stays_actionable_and_bounded() {
        let error = format_provider_error(&json!({"type":"internal_error"}));
        assert_eq!(
            error,
            "local AI returned an error during streaming (no provider message)"
        );

        let long = format_provider_error(&json!({"message":"x".repeat(500)}));
        assert_eq!(
            long.chars().count(),
            "local AI streaming error: ".len() + 400
        );
    }

    #[tokio::test]
    async fn model_and_effective_backend_options_are_retrieved_without_path_queries() {
        use std::{
            io::{Read, Write},
            net::TcpListener,
            thread,
        };
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let server = thread::spawn(move || {
            for (expected_path, body) in [
                (
                    "/v1/models/local-model",
                    r#"{"id":"local-model","downloaded":true,"labels":["chat"],"recipe":"llamacpp"}"#,
                ),
                (
                    "/v1/models/local-model/options",
                    r#"{"effective":{"llamacpp_backend":"Vulkan","llamacpp_device":"GPU 0"}}"#,
                ),
            ] {
                let (mut socket, _) = listener.accept().unwrap();
                let mut request = [0; 2048];
                let count = socket.read(&mut request).unwrap();
                let request = String::from_utf8_lossy(&request[..count]);
                assert!(request.starts_with(&format!("GET {expected_path} HTTP/1.1")));
                assert!(!request.contains("include_paths"));
                write!(socket, "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}", body.len(), body).unwrap();
            }
        });
        let client = LemonadeClient::new().unwrap();
        let endpoint = format!("http://{address}");
        let details = client.model(&endpoint, "local-model", None).await.unwrap();
        let options = client
            .model_options(&endpoint, "local-model", None)
            .await
            .unwrap();
        server.join().unwrap();
        assert_eq!(details["labels"][0], "chat");
        assert_eq!(options["effective"]["llamacpp_backend"], "Vulkan");
        assert_eq!(options["effective"]["llamacpp_device"], "GPU 0");
    }

    #[tokio::test]
    async fn successful_transcription_response_with_blank_text_is_rejected() {
        use std::{
            io::{Read, Write},
            net::TcpListener,
            thread,
        };
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let server = thread::spawn(move || {
            let (mut socket, _) = listener.accept().unwrap();
            let mut request = [0; 8192];
            let _ = socket.read(&mut request).unwrap();
            let body = r#"{"text":"   "}"#;
            write!(socket, "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}", body.len(), body).unwrap();
        });
        let client = LemonadeClient::new().unwrap();
        let result = client
            .transcribe_wav(
                &format!("http://{address}"),
                "whisper",
                "auto",
                vec![0; 46],
                None,
                &tokio_util::sync::CancellationToken::new(),
            )
            .await;
        server.join().unwrap();
        assert!(result
            .unwrap_err()
            .to_string()
            .contains("empty transcription text"));
    }

    #[tokio::test]
    async fn transcription_uses_selected_whisper_model_and_preserves_http_diagnostics() {
        use std::{
            io::{Read, Write},
            net::TcpListener,
            thread,
        };
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let server = thread::spawn(move || {
            let (mut socket, _) = listener.accept().unwrap();
            let mut request = Vec::new();
            let mut buffer = [0; 2048];
            let header_end = loop {
                let count = socket.read(&mut buffer).unwrap();
                request.extend_from_slice(&buffer[..count]);
                if let Some(index) = request.windows(4).position(|part| part == b"\r\n\r\n") {
                    break index + 4;
                }
            };
            let header = String::from_utf8_lossy(&request[..header_end]);
            let length = header
                .lines()
                .find_map(|line| {
                    let (key, value) = line.split_once(':')?;
                    key.eq_ignore_ascii_case("content-length")
                        .then(|| value.trim().parse::<usize>().ok())
                        .flatten()
                })
                .unwrap();
            while request.len() < header_end + length {
                let count = socket.read(&mut buffer).unwrap();
                request.extend_from_slice(&buffer[..count]);
            }
            let body = String::from_utf8_lossy(&request[header_end..]);
            assert!(body.contains("name=\"model\""));
            assert!(body.contains("whisper-selected-2026"));
            assert!(body.contains("name=\"file\"; filename=\"push-to-talk.wav\""));
            let response = r#"{"error":{"message":"NPU backend device removed"}}"#;
            write!(socket, "HTTP/1.1 503 Service Unavailable\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}", response.len(), response).unwrap();
        });
        let result = LemonadeClient::new()
            .unwrap()
            .transcribe_wav(
                &format!("http://{address}"),
                "whisper-selected-2026",
                "auto",
                vec![0; 46],
                None,
                &tokio_util::sync::CancellationToken::new(),
            )
            .await;
        server.join().unwrap();
        let error = result.unwrap_err().to_string();
        assert!(error.contains("Whisper transcription failed: HTTP 503 (device_removed)"));
        assert!(error.contains("NPU backend device removed"));
    }
}
