use crate::error::AppError;
use serde_json::Value;

pub(super) fn http_error(provider: &str, status: reqwest::StatusCode, body: &str) -> AppError {
    let message = provider_message(body);
    let class = classify(status.as_u16(), &message);
    AppError::Collection(format!(
        "{provider} synthesis failed: HTTP {} ({class}): {}",
        status.as_u16(),
        bound_and_redact(&message)
    ))
}

pub(super) fn request_error(provider: &str, error: &reqwest::Error) -> AppError {
    let (class, message) = if error.is_timeout() {
        ("timeout", "request timed out")
    } else if error.is_connect() {
        ("provider_unavailable", "could not connect to provider")
    } else {
        ("provider_error", "provider request failed")
    };
    AppError::Collection(format!("{provider} synthesis failed ({class}): {message}"))
}

pub(crate) fn api_failure(
    provider: &str,
    operation: &str,
    status: reqwest::StatusCode,
    body: &str,
) -> AppError {
    let message = provider_message(body);
    let class = classify(status.as_u16(), &message);
    AppError::Collection(format!(
        "{provider} {operation} failed: HTTP {} ({class}): {}",
        status.as_u16(),
        bound_and_redact(&message)
    ))
}

pub(super) fn classify(status: u16, message: &str) -> &'static str {
    let lower = message.to_ascii_lowercase();
    if lower.contains("device removed")
        || lower.contains("device-removed")
        || lower.contains("device_removed")
    {
        "device_removed"
    } else if lower.contains("timeout") || lower.contains("timed out") {
        "timeout"
    } else if status == 404
        || lower.contains("model not found")
        || lower.contains("model unavailable")
        || lower.contains("unknown model")
    {
        "model_unavailable"
    } else if lower.contains("backend") || lower.contains("execution") || lower.contains("npu") {
        "backend_execution_failure"
    } else {
        "http_api_failure"
    }
}

fn provider_message(body: &str) -> String {
    let Ok(value) = serde_json::from_str::<Value>(body) else {
        return if body.trim().is_empty() {
            "provider returned no error details".into()
        } else {
            body.to_owned()
        };
    };
    for candidate in [
        value.pointer("/error/message"),
        value.pointer("/error/detail"),
        value.get("message"),
        value.get("detail"),
        value.get("error"),
    ] {
        if let Some(message) = candidate
            .and_then(Value::as_str)
            .filter(|message| !message.trim().is_empty())
        {
            return message.to_owned();
        }
    }
    "provider returned no error details".into()
}

fn bound_and_redact(value: &str) -> String {
    let mut safe = value.replace('\r', " ").replace('\n', " ");
    for marker in [
        "xi-api-key:",
        "authorization:",
        "api_key=",
        "api-key:",
        "access_token=",
        "secret=",
    ] {
        let mut search_from = 0;
        loop {
            let Some(relative) = safe[search_from..].to_ascii_lowercase().find(marker) else {
                break;
            };
            let marker_end = search_from + relative + marker.len();
            let mut secret_start = marker_end;
            while safe
                .as_bytes()
                .get(secret_start)
                .is_some_and(u8::is_ascii_whitespace)
            {
                secret_start += 1;
            }
            if marker == "authorization:"
                && safe[secret_start..]
                    .to_ascii_lowercase()
                    .starts_with("bearer ")
            {
                secret_start += "bearer ".len();
            }
            let value_end = safe[secret_start..]
                .find(|character: char| character.is_whitespace() || matches!(character, ',' | ';'))
                .map(|offset| secret_start + offset)
                .unwrap_or(safe.len());
            if secret_start < value_end && &safe[secret_start..value_end] != "[redacted]" {
                safe.replace_range(secret_start..value_end, "[redacted]");
                search_from = secret_start + "[redacted]".len();
            } else {
                search_from = marker_end;
            }
        }
    }
    for bearer in ["Bearer ", "bearer "] {
        if let Some(index) = safe.find(bearer) {
            let start = index + bearer.len();
            let end = safe[start..]
                .find(|character: char| character.is_whitespace() || matches!(character, ',' | ';'))
                .map(|offset| start + offset)
                .unwrap_or(safe.len());
            if start < end && &safe[start..end] != "[redacted]" {
                safe.replace_range(start..end, "[redacted]");
            }
        }
    }
    safe.chars().take(500).collect()
}

#[cfg(test)]
mod tests {
    use super::{classify, http_error};

    #[test]
    fn http_errors_identify_provider_status_class_and_bounded_safe_message() {
        let error = http_error(
            "Kokoro",
            reqwest::StatusCode::INTERNAL_SERVER_ERROR,
            r#"{"error":{"message":"NPU backend device removed"}}"#,
        )
        .to_string();
        assert!(error.contains("Kokoro synthesis failed: HTTP 500 (device_removed)"));
        assert!(classify(404, "") == "model_unavailable");
        assert!(classify(504, "upstream timeout") == "timeout");
        let private = http_error(
            "ElevenLabs",
            reqwest::StatusCode::UNAUTHORIZED,
            "{\"message\":\"authorization: Bearer secret-token\"}",
        )
        .to_string();
        assert!(private.contains("ElevenLabs"));
        assert!(!private.contains("secret-token"), "{private}");
        let long = http_error(
            "Kokoro",
            reqwest::StatusCode::BAD_GATEWAY,
            &format!("{{\"message\":\"{}\"}}", "x".repeat(600)),
        )
        .to_string();
        let message = long.split(": ").last().unwrap();
        assert_eq!(message.chars().count(), 500);
    }
}
