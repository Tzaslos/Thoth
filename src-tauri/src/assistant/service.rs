use std::{collections::HashMap, path::PathBuf, sync::Arc, time::Duration};

use keyring::Entry;
use serde::Serialize;
use serde_json::{json, Value};
use sqlx::Row;
use tauri::{AppHandle, Emitter};
use tokio::sync::Mutex;
use tokio_util::sync::CancellationToken;
use uuid::Uuid;

use crate::{
    db::Database,
    error::AppError,
    permissions::{ClientIdentity, PermissionService},
};

use super::{
    context, conversation,
    model_provider::{validate_endpoint, validate_remote_endpoint, LemonadeClient},
    tool_executor, tool_registry,
};

const ASSISTANT_ID: &str = "thoth-desktop-assistant";
const MAX_TOOL_CALLS: usize = 6;
const MAX_TEXT_LENGTH: usize = 10_000;
const MAX_AUDIO_BYTES: usize = 16 * 1024 * 1024;
const KEYRING_SERVICE: &str = "THOTH.Assistant";

#[derive(Clone)]
pub struct AssistantService {
    database: Database,
    permissions: PermissionService,
    lemonade: LemonadeClient,
    inflight: Arc<Mutex<HashMap<String, CancellationToken>>>,
    ephemeral: Arc<Mutex<HashMap<String, Vec<AssistantMessage>>>>,
    retained_audio_directory: PathBuf,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Conversation {
    pub conversation_id: String,
    pub title: String,
    pub model_id: Option<String>,
    pub created_at: String,
    pub updated_at: String,
    pub message_count: i64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AssistantMessage {
    pub message_id: String,
    pub conversation_id: String,
    pub role: String,
    pub content: String,
    pub model_id: Option<String>,
    pub tool_name: Option<String>,
    pub tool_call_id: Option<String>,
    pub tool_calls_json: Option<String>,
    pub tool_data_json: Option<String>,
    pub created_at: String,
}

impl AssistantMessage {
    pub(super) fn to_openai_value(&self) -> Value {
        conversation::to_openai_value(self)
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AssistantEvent {
    pub request_id: String,
    pub conversation_id: String,
    pub event: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub content: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tool_name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub status: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub result: Option<Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub observed_at: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub quality_status: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub provider: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sample_rate: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub audio_mime: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub audio_chunk: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AssistantModel {
    pub id: String,
    pub downloaded: bool,
    pub labels: Vec<String>,
    pub recipe: Option<String>,
    pub explicit_deployment: Option<String>,
    pub inferred_deployment: Option<String>,
    pub effective_deployment: Option<String>,
    pub capabilities: Vec<String>,
    pub supported_backends: Vec<String>,
    pub max_context_window: Option<u64>,
    pub context_length: Option<u64>,
    pub components: Vec<Value>,
    pub checkpoint_status: Option<Value>,
    pub recipe_options: Value,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AssistantModelDetails {
    pub model: AssistantModel,
    pub effective_options: Option<Value>,
    pub detail_supported: bool,
    pub options_supported: bool,
    pub runtime_options_error: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AssistantTaskCapability {
    pub model_id: String,
    pub task_type: String,
    pub test_status: Option<String>,
    pub tested_at: Option<String>,
    pub failure_classification: Option<String>,
    pub failure_message: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AssistantTtsTestResponse {
    pub capability: AssistantTaskCapability,
    pub audio_base64: Option<String>,
    pub mime_type: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AssistantModelCapability {
    pub model_id: String,
    pub tool_calling_supported: bool,
    pub tested_at: Option<String>,
    pub failure_reason: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AssistantSetting {
    pub key: String,
    pub value: String,
}

impl AssistantService {
    pub fn new(database: Database, retained_audio_directory: PathBuf) -> Result<Self, AppError> {
        Ok(Self {
            permissions: PermissionService::new(database.clone()),
            lemonade: LemonadeClient::new()?,
            database,
            inflight: Arc::new(Mutex::new(HashMap::new())),
            ephemeral: Arc::new(Mutex::new(HashMap::new())),
            retained_audio_directory,
        })
    }

    pub async fn settings(&self) -> Result<Vec<AssistantSetting>, AppError> {
        let settings = self.database.settings().await?;
        let mut output = settings
            .into_iter()
            .filter(|(key, _)| key.starts_with("assistant_"))
            .map(|(key, value)| AssistantSetting { key, value })
            .collect::<Vec<_>>();
        output.push(AssistantSetting {
            key: "assistant_lemonade_api_key_configured".into(),
            value: bool_text(self.has_credential("lemonade_api_key")),
        });
        output.push(AssistantSetting {
            key: "assistant_elevenlabs_api_key_configured".into(),
            value: bool_text(self.has_credential("elevenlabs_api_key")),
        });
        output.push(AssistantSetting {
            key: "assistant_remote_ai_credential_configured".into(),
            value: bool_text(self.has_credential("remote_gateway_credential")),
        });
        Ok(output)
    }

    pub async fn update_setting(&self, key: &str, value: &str) -> Result<(), AppError> {
        let allowed = [
            "assistant_lemonade_endpoint",
            "assistant_ai_connection_mode",
            "assistant_remote_ai_endpoint",
            "assistant_remote_ai_client_id",
            "assistant_model_id",
            "assistant_temperature",
            "assistant_max_response_tokens",
            "assistant_context_limit",
            "assistant_history_enabled",
            "assistant_retention_days",
            "assistant_whisper_model_id",
            "assistant_kokoro_model_id",
            "assistant_input_language",
            "assistant_recording_limit_seconds",
            "assistant_tts_provider",
            "assistant_elevenlabs_enabled",
            "assistant_elevenlabs_consent",
            "assistant_elevenlabs_voice_id",
            "assistant_elevenlabs_model_id",
            "assistant_kokoro_enabled",
            "assistant_kokoro_voice",
            "assistant_auto_fallback",
            "assistant_speaking_speed",
            "assistant_playback_volume",
            "assistant_audio_retention",
        ];
        if !allowed.contains(&key) || value.len() > 4096 || value.contains('\0') {
            return Err(invalid("unsupported assistant setting"));
        }
        match key {
            "assistant_lemonade_endpoint" => validate_endpoint(value)?,
            "assistant_ai_connection_mode" => {
                if !matches!(value, "local" | "remote" | "disabled") {
                    return Err(invalid(
                        "AI connection mode must be local, remote, or disabled",
                    ));
                }
            }
            "assistant_remote_ai_endpoint" => {
                if !value.trim().is_empty() {
                    validate_remote_endpoint(value)?;
                }
            }
            "assistant_remote_ai_client_id" => {
                if value.len() > 100 || value.chars().any(char::is_control) {
                    return Err(invalid(
                        "remote client ID must be at most 100 printable characters",
                    ));
                }
            }
            "assistant_model_id"
            | "assistant_whisper_model_id"
            | "assistant_kokoro_model_id"
            | "assistant_elevenlabs_voice_id"
            | "assistant_elevenlabs_model_id"
            | "assistant_kokoro_voice" => {
                if value.len() > 200 || value.contains('\n') || value.contains('\r') {
                    return Err(invalid(
                        "model and voice identifiers must be at most 200 characters",
                    ));
                }
            }
            "assistant_temperature" => validate_number(value, 0.0, 2.0, key)?,
            "assistant_speaking_speed" => validate_number(value, 0.5, 2.0, key)?,
            "assistant_playback_volume" => validate_number(value, 0.0, 1.0, key)?,
            "assistant_max_response_tokens" => validate_integer(value, 64, 8192, key)?,
            "assistant_context_limit" => validate_integer(value, 1000, 128000, key)?,
            "assistant_retention_days" => validate_integer(value, 1, 3650, key)?,
            "assistant_recording_limit_seconds" => validate_integer(value, 5, 300, key)?,
            "assistant_history_enabled"
            | "assistant_elevenlabs_enabled"
            | "assistant_elevenlabs_consent"
            | "assistant_kokoro_enabled"
            | "assistant_auto_fallback"
            | "assistant_audio_retention" => {
                if !matches!(value, "true" | "false") {
                    return Err(invalid("setting must be true or false"));
                }
            }
            "assistant_tts_provider" => {
                if !matches!(value, "auto" | "elevenlabs" | "kokoro") {
                    return Err(invalid("TTS provider must be auto, elevenlabs, or kokoro"));
                }
            }
            "assistant_input_language" => {
                if value.len() > 12 || !value.bytes().all(|c| c.is_ascii_alphabetic() || c == b'-')
                {
                    return Err(invalid("language must be auto or an ISO language code"));
                }
            }
            _ => {}
        }
        if key == "assistant_elevenlabs_enabled"
            && value == "true"
            && self.setting("assistant_elevenlabs_consent").await? != "true"
        {
            return Err(invalid(
                "confirm ElevenLabs cloud speech privacy before enabling it",
            ));
        }
        self.database.set_setting(key, value).await
    }

    pub fn store_secret(&self, account: &str, secret: &str) -> Result<(), AppError> {
        if !matches!(
            account,
            "lemonade_api_key" | "elevenlabs_api_key" | "remote_gateway_credential"
        ) || secret.trim().is_empty()
            || secret.len() > 512
            || secret.contains('\0')
        {
            return Err(invalid(
                "credential is empty, too long, or has an unsupported type",
            ));
        }
        Entry::new(KEYRING_SERVICE, account)
            .map_err(|_| AppError::Collection("Windows Credential Manager is unavailable".into()))?
            .set_password(secret)
            .map_err(|_| {
                AppError::Collection(
                    "credential could not be stored in Windows Credential Manager".into(),
                )
            })
    }

    pub fn remove_secret(&self, account: &str) -> Result<(), AppError> {
        if !matches!(
            account,
            "lemonade_api_key" | "elevenlabs_api_key" | "remote_gateway_credential"
        ) {
            return Err(invalid("unsupported credential type"));
        }
        match Entry::new(KEYRING_SERVICE, account)
            .map_err(|_| AppError::Collection("Windows Credential Manager is unavailable".into()))?
            .delete_credential()
        {
            Ok(()) => Ok(()),
            Err(keyring::Error::NoEntry) => Ok(()),
            Err(_) => Err(AppError::Collection(
                "credential could not be removed from Windows Credential Manager".into(),
            )),
        }
    }

    fn secret(&self, account: &str) -> Option<String> {
        Entry::new(KEYRING_SERVICE, account)
            .ok()?
            .get_password()
            .ok()
    }
    fn has_credential(&self, account: &str) -> bool {
        self.secret(account).is_some()
    }

    async fn provider_connection(&self) -> Result<(String, Option<String>), AppError> {
        match self.setting("assistant_ai_connection_mode").await?.as_str() {
            "remote" => {
                let endpoint = self.setting("assistant_remote_ai_endpoint").await?;
                validate_remote_endpoint(&endpoint)?;
                if self
                    .setting("assistant_remote_ai_client_id")
                    .await?
                    .trim()
                    .is_empty()
                {
                    return Err(invalid("configure the remote client ID before connecting"));
                }
                let credential = self
                    .secret("remote_gateway_credential")
                    .filter(|value| !value.trim().is_empty())
                    .ok_or_else(|| {
                        invalid(
                            "store the remote AI client credential in Windows Credential Manager",
                        )
                    })?;
                let client_id = self.setting("assistant_remote_ai_client_id").await?;
                Ok((
                    endpoint.trim_end_matches('/').to_owned(),
                    Some(format!("thoth-remote:{client_id}:{credential}")),
                ))
            }
            "disabled" => Err(invalid("AI connection is disabled in Assistant Settings")),
            _ => Ok((
                self.setting("assistant_lemonade_endpoint").await?,
                self.secret("lemonade_api_key"),
            )),
        }
    }

    pub async fn models(&self) -> Result<Vec<AssistantModel>, AppError> {
        let (endpoint, key) = self.provider_connection().await?;
        let response = self.lemonade.models(&endpoint, key.as_deref()).await?;
        let rows = response
            .get("data")
            .and_then(Value::as_array)
            .ok_or_else(|| {
                AppError::Collection("Lemonade returned an invalid model list".into())
            })?;
        Ok(rows
            .iter()
            .filter_map(|row| {
                let id = row.get("id")?.as_str()?.to_owned();
                Some(model_from_value(row, id))
            })
            .collect())
    }

    pub async fn model_details(&self, model_id: &str) -> Result<AssistantModelDetails, AppError> {
        validate_model_id(model_id)?;
        let (endpoint, key) = self.provider_connection().await?;
        let listed = self
            .models()
            .await?
            .into_iter()
            .find(|model| model.id == model_id)
            .ok_or_else(|| AppError::InvalidSetting("model is not listed by Lemonade".into()))?;
        let detail = self
            .lemonade
            .model(&endpoint, model_id, key.as_deref())
            .await;
        let (model, detail_supported) = match detail {
            Ok(value) => (model_from_value(&value, model_id.to_owned()), true),
            Err(_) => (listed, false),
        };
        match self
            .lemonade
            .model_options(&endpoint, model_id, key.as_deref())
            .await
        {
            Ok(options) => Ok(AssistantModelDetails {
                model,
                effective_options: Some(sanitize_model_metadata(&options)),
                detail_supported,
                options_supported: true,
                runtime_options_error: None,
            }),
            Err(error) => Ok(AssistantModelDetails {
                model,
                effective_options: None,
                detail_supported,
                options_supported: false,
                runtime_options_error: Some(if error.to_string().contains("HTTP 404") {
                    "Lemonade does not expose effective per-model options for this model.".into()
                } else {
                    bounded_message(&error.to_string(), 240)
                }),
            }),
        }
    }

    pub async fn refresh_models(&self) -> Result<Vec<AssistantModel>, AppError> {
        self.models().await
    }

    pub async fn health(&self) -> Result<Value, AppError> {
        let (endpoint, key) = self.provider_connection().await?;
        let health = self.lemonade.health(&endpoint, key.as_deref()).await?;
        let models = self.models().await?;
        let selected = self.setting("assistant_model_id").await?;
        let available = models.iter().any(|m| m.id == selected && m.downloaded);
        Ok(
            json!({"connected":true,"serverVersion":health.get("version").cloned().unwrap_or(Value::Null),"status":health.get("status").cloned().unwrap_or(Value::Null),"selectedModel":selected,"modelAvailable":available,"loadedModel":health.get("model_loaded").cloned().unwrap_or(Value::Null),"apiKeyConfigured":self.has_credential("lemonade_api_key")}),
        )
    }

    pub async fn test_tool_calling(
        &self,
        model: &str,
    ) -> Result<AssistantModelCapability, AppError> {
        validate_model_id(model)?;
        self.validate_model_for_task(model, "tool_calling").await?;
        let (endpoint, key) = self.provider_connection().await?;
        let result = self
            .lemonade
            .probe_tool_calling(&endpoint, model, key.as_deref())
            .await;
        let (supported, failure) = match result {
            Ok(true) => (true, None),
            Ok(false) => (
                false,
                Some("model did not return a valid structured tool call".to_owned()),
            ),
            Err(error) => (false, Some(error.to_string())),
        };
        sqlx::query("INSERT INTO assistant_model_capabilities(model_id,tool_calling_supported,failure_reason,tested_at) VALUES(?,?,?,strftime('%Y-%m-%dT%H:%M:%fZ','now')) ON CONFLICT(model_id) DO UPDATE SET tool_calling_supported=excluded.tool_calling_supported,failure_reason=excluded.failure_reason,tested_at=excluded.tested_at")
            .bind(model).bind(supported).bind(&failure).execute(&self.database.pool).await?;
        self.record_task_capability(model, "tool_calling", supported, failure.as_deref())
            .await?;
        Ok(AssistantModelCapability {
            model_id: model.into(),
            tool_calling_supported: supported,
            tested_at: Some(now_rfc3339()),
            failure_reason: failure,
        })
    }

    pub async fn task_capability(
        &self,
        model_id: &str,
        task_type: &str,
    ) -> Result<AssistantTaskCapability, AppError> {
        validate_model_id(model_id)?;
        validate_task_type(task_type)?;
        let row = sqlx::query("SELECT test_status,tested_at,failure_classification,failure_message FROM assistant_model_task_capabilities WHERE model_id=? AND task_type=?")
            .bind(model_id).bind(task_type).fetch_optional(&self.database.pool).await?;
        let failure_message = row.as_ref().and_then(|r| {
            r.try_get::<Option<String>, _>("failure_message")
                .ok()
                .flatten()
        });
        Ok(AssistantTaskCapability {
            model_id: model_id.to_owned(),
            task_type: task_type.to_owned(),
            test_status: row.as_ref().and_then(|r| r.try_get("test_status").ok()),
            tested_at: row.as_ref().and_then(|r| r.try_get("tested_at").ok()),
            failure_classification: row
                .as_ref()
                .and_then(|r| r.try_get("failure_classification").ok().flatten()),
            failure_message: failure_message.map(|message| bounded_message(&message, 1000)),
        })
    }

    async fn record_task_capability(
        &self,
        model_id: &str,
        task_type: &str,
        passed: bool,
        failure: Option<&str>,
    ) -> Result<(), AppError> {
        let message = failure.map(|value| bounded_message(value, 1000));
        let classification = failure.map(classify_model_failure);
        sqlx::query("INSERT INTO assistant_model_task_capabilities(model_id,task_type,test_status,tested_at,failure_classification,failure_message) VALUES(?,?,?,strftime('%Y-%m-%dT%H:%M:%fZ','now'),?,?) ON CONFLICT(model_id,task_type) DO UPDATE SET test_status=excluded.test_status,tested_at=excluded.tested_at,failure_classification=excluded.failure_classification,failure_message=excluded.failure_message")
            .bind(model_id).bind(task_type).bind(if passed {"passed"} else {"failed"}).bind(classification).bind(message).execute(&self.database.pool).await?;
        Ok(())
    }

    pub async fn test_transcription(
        &self,
        model_id: &str,
        wav: Vec<u8>,
    ) -> Result<AssistantTaskCapability, AppError> {
        validate_model_id(model_id)?;
        self.validate_model_for_task(model_id, "transcription")
            .await?;
        let result = async {
            validate_wav(&wav)?;
            if wav.len() > 15 * 32_000 + 44 {
                return Err(invalid(
                    "transcription test recording must be 15 seconds or shorter",
                ));
            }
            let (endpoint, key) = self.provider_connection().await?;
            let language = self.setting("assistant_input_language").await?;
            let _transcript = self
                .lemonade
                .transcribe_wav(
                    &endpoint,
                    model_id,
                    &language,
                    wav,
                    key.as_deref(),
                    &CancellationToken::new(),
                )
                .await?;
            Ok::<(), AppError>(())
        }
        .await;
        let failure = result.as_ref().err().map(ToString::to_string);
        self.record_task_capability(
            model_id,
            "transcription",
            result.is_ok(),
            failure.as_deref(),
        )
        .await?;
        self.task_capability(model_id, "transcription").await
    }

    pub async fn validate_model_for_task(
        &self,
        model_id: &str,
        task_type: &str,
    ) -> Result<(), AppError> {
        let model = self
            .models()
            .await?
            .into_iter()
            .find(|model| model.id == model_id && model.downloaded)
            .ok_or_else(|| {
                AppError::InvalidSetting(
                    "model is not downloaded on the configured Lemonade server".into(),
                )
            })?;
        if !model_supports_task(&model.labels, model.recipe.as_deref(), task_type) {
            return Err(invalid(
                "selected model does not advertise this deployment capability",
            ));
        }
        Ok(())
    }

    pub async fn test_tts(&self, model_id: &str) -> Result<AssistantTtsTestResponse, AppError> {
        validate_model_id(model_id)?;
        self.validate_model_for_task(model_id, "tts").await?;
        let result = async {
            let (endpoint, remote_auth) = self.provider_connection().await?;
            let (remote_client_id, remote_credential) = remote_auth
                .as_deref()
                .and_then(|auth| auth.strip_prefix("thoth-remote:"))
                .and_then(|value| value.split_once(':'))
                .map(|(id, credential)| (Some(id.to_owned()), Some(credential.to_owned())))
                .unwrap_or((None, None));
            let settings = crate::voice::voice_settings::VoiceSettings {
                provider: "kokoro".into(),
                lemonade_endpoint: endpoint,
                remote_client_id,
                remote_credential,
                elevenlabs_enabled: false,
                elevenlabs_consent: false,
                elevenlabs_voice_id: String::new(),
                elevenlabs_model_id: String::new(),
                kokoro_enabled: true,
                kokoro_model_id: model_id.to_owned(),
                kokoro_voice: self.setting("assistant_kokoro_voice").await?,
                auto_fallback: false,
                speed: self
                    .setting("assistant_speaking_speed")
                    .await?
                    .parse()
                    .unwrap_or(1.0),
                volume: 1.0,
                elevenlabs_key: None,
            };
            use crate::voice::provider::TtsProvider;
            let audio = crate::voice::kokoro::KokoroProvider::new(settings)?
                .synthesize("THOTH local speech test.", &CancellationToken::new())
                .await?;
            if !audio.bytes.starts_with(b"RIFF")
                || audio.bytes.get(8..12) != Some(b"WAVE")
                || audio.bytes.len() < 44
            {
                return Err(AppError::Collection(
                    "selected TTS model returned invalid WAV audio".into(),
                ));
            }
            Ok::<_, AppError>(audio)
        }
        .await;
        let failure = result.as_ref().err().map(ToString::to_string);
        self.record_task_capability(model_id, "tts", result.is_ok(), failure.as_deref())
            .await?;
        let (audio_base64, mime_type) = match result {
            Ok(audio) => (
                Some(base64::Engine::encode(
                    &base64::engine::general_purpose::STANDARD,
                    audio.bytes,
                )),
                Some(audio.mime.to_owned()),
            ),
            Err(_) => (None, None),
        };
        Ok(AssistantTtsTestResponse {
            capability: self.task_capability(model_id, "tts").await?,
            audio_base64,
            mime_type,
        })
    }

    pub async fn capability(
        &self,
        model: &str,
    ) -> Result<Option<AssistantModelCapability>, AppError> {
        let row=sqlx::query("SELECT tool_calling_supported,tested_at,failure_reason FROM assistant_model_capabilities WHERE model_id=?").bind(model).fetch_optional(&self.database.pool).await?;
        Ok(row.map(|r| AssistantModelCapability {
            model_id: model.to_owned(),
            tool_calling_supported: r
                .try_get::<bool, _>("tool_calling_supported")
                .unwrap_or(false),
            tested_at: r.try_get("tested_at").ok(),
            failure_reason: r
                .try_get::<Option<String>, _>("failure_reason")
                .ok()
                .flatten()
                .map(|message| bounded_message(&message, 1000)),
        }))
    }

    pub async fn conversations(&self) -> Result<Vec<Conversation>, AppError> {
        if self.setting("assistant_history_enabled").await? != "true" {
            return Ok(Vec::new());
        }
        conversation::list(
            &self.database,
            self.setting("assistant_retention_days")
                .await?
                .parse()
                .unwrap_or(365),
        )
        .await
    }

    pub async fn new_conversation(&self) -> Result<String, AppError> {
        let id = Uuid::new_v4().to_string();
        if self.setting("assistant_history_enabled").await? == "true" {
            conversation::create(&self.database, &id).await?;
        }
        Ok(id)
    }

    pub async fn messages(&self, id: &str) -> Result<Vec<AssistantMessage>, AppError> {
        validate_identifier(id, "conversationId")?;
        if self.setting("assistant_history_enabled").await? == "true" {
            conversation::messages(&self.database, id).await
        } else {
            Ok(self
                .ephemeral
                .lock()
                .await
                .get(id)
                .cloned()
                .unwrap_or_default())
        }
    }

    pub async fn rename_conversation(&self, id: &str, title: &str) -> Result<(), AppError> {
        validate_identifier(id, "conversationId")?;
        if self.setting("assistant_history_enabled").await? == "true" {
            conversation::rename(&self.database, id, title).await
        } else {
            Ok(())
        }
    }
    pub async fn delete_conversation(&self, id: &str) -> Result<(), AppError> {
        validate_identifier(id, "conversationId")?;
        if self.setting("assistant_history_enabled").await? == "true" {
            conversation::delete(&self.database, id).await?;
        }
        self.ephemeral.lock().await.remove(id);
        Ok(())
    }
    pub async fn clear_history(&self) -> Result<(), AppError> {
        conversation::clear(&self.database).await?;
        self.ephemeral.lock().await.clear();
        self.clear_retained_audio().await?;
        Ok(())
    }

    pub async fn cancel(&self, request_id: &str) -> bool {
        if let Some(token) = self.inflight.lock().await.get(request_id) {
            token.cancel();
            true
        } else {
            false
        }
    }

    pub async fn send_message(
        &self,
        app: &AppHandle,
        request_id: &str,
        conversation_id: &str,
        text: &str,
    ) -> Result<(), AppError> {
        validate_identifier(request_id, "requestId")?;
        validate_identifier(conversation_id, "conversationId")?;
        if text.trim().is_empty() || text.len() > MAX_TEXT_LENGTH {
            return Err(invalid("message must contain 1 to 10,000 characters"));
        }
        let token = CancellationToken::new();
        self.inflight
            .lock()
            .await
            .insert(request_id.to_owned(), token.clone());
        let result = self
            .send_inner(app, request_id, conversation_id, text, &token)
            .await;
        self.inflight.lock().await.remove(request_id);
        result
    }

    async fn send_inner(
        &self,
        app: &AppHandle,
        request_id: &str,
        conversation_id: &str,
        text: &str,
        cancel: &CancellationToken,
    ) -> Result<(), AppError> {
        let history_enabled = self.setting("assistant_history_enabled").await? == "true";
        if history_enabled
            && sqlx::query_scalar::<_, i64>(
                "SELECT count(*) FROM assistant_conversations WHERE conversation_id=?",
            )
            .bind(conversation_id)
            .fetch_one(&self.database.pool)
            .await?
                == 0
        {
            return Err(invalid("unknown assistant conversation"));
        }
        self.save_message(
            conversation_id,
            "user",
            text,
            None,
            None,
            None,
            None,
            None,
            history_enabled,
        )
        .await?;
        emit(
            app,
            AssistantEvent::basic(request_id, conversation_id, "started", None),
        );
        let (endpoint, key) = self.provider_connection().await?;
        let model = self.setting("assistant_model_id").await?;
        let models = self.models().await?;
        let selected_model = models
            .iter()
            .find(|item| item.id == model && item.downloaded)
            .ok_or_else(|| {
                AppError::Collection("selected model is not downloaded on Lemonade".into())
            })?;
        if !model_supports_task(
            &selected_model.labels,
            selected_model.recipe.as_deref(),
            "chat",
        ) {
            return Err(invalid(
                "selected model does not have an effective chat deployment",
            ));
        }
        let temperature = self
            .setting("assistant_temperature")
            .await?
            .parse::<f32>()
            .unwrap_or(0.2);
        let max_tokens = self
            .setting("assistant_max_response_tokens")
            .await?
            .parse::<u32>()
            .unwrap_or(1200);
        let context_limit = self
            .setting("assistant_context_limit")
            .await?
            .parse::<usize>()
            .unwrap_or(16000);
        let capability = self.capability(&model).await?;
        let tool_enabled = capability
            .as_ref()
            .is_some_and(|value| value.tool_calling_supported);
        let definitions = tool_enabled.then(tool_registry::definitions);
        let mut history = self.messages(conversation_id).await?;
        let mut tool_count = 0usize;
        for _turn in 0..=MAX_TOOL_CALLS {
            if cancel.is_cancelled() {
                return Err(AppError::Collection(
                    "assistant request was cancelled".into(),
                ));
            }
            let messages = context::build_messages(&history, context_limit, tool_enabled);
            let tools = if tool_count >= MAX_TOOL_CALLS {
                None
            } else {
                definitions.as_deref()
            };
            let mut completion = self
                .lemonade
                .chat_stream(
                    &endpoint,
                    &model,
                    &messages,
                    tools,
                    temperature,
                    max_tokens,
                    key.as_deref(),
                    cancel,
                    |delta| {
                        emit(
                            app,
                            AssistantEvent::basic(
                                request_id,
                                conversation_id,
                                "text_delta",
                                Some(delta),
                            ),
                        )
                    },
                )
                .await?;
            if completion.tool_calls.is_empty() {
                if completion.content.is_empty() {
                    return Err(AppError::Collection(
                        "local model returned no visible response".into(),
                    ));
                }
                self.save_message(
                    conversation_id,
                    "assistant",
                    &completion.content,
                    Some(&model),
                    None,
                    None,
                    None,
                    None,
                    history_enabled,
                )
                .await?;
                emit(
                    app,
                    AssistantEvent::basic(
                        request_id,
                        conversation_id,
                        "completed",
                        Some(completion.content),
                    ),
                );
                return Ok(());
            }
            if !tool_enabled {
                return Err(AppError::Collection("selected model has not passed the tool-calling compatibility check; switch to text-only chat or test its tools".into()));
            }
            if tool_count + completion.tool_calls.len() > MAX_TOOL_CALLS {
                return Err(AppError::Collection(
                    "assistant reached the six-tool-call limit for this turn".into(),
                ));
            }
            let mut seen_call_ids = Vec::new();
            for call in &mut completion.tool_calls {
                if call.id.is_empty() || seen_call_ids.contains(&call.id) {
                    call.id = Uuid::new_v4().to_string();
                }
                seen_call_ids.push(call.id.clone());
            }
            let assistant_tool_calls=completion.tool_calls.iter().map(|call|json!({"id":call.id,"type":"function","function":{"name":call.name,"arguments":call.arguments}})).collect::<Vec<_>>();
            let assistant_tool_value = Value::Array(assistant_tool_calls.clone());
            let message = self
                .save_message(
                    conversation_id,
                    "assistant",
                    &completion.content,
                    Some(&model),
                    None,
                    None,
                    Some(&assistant_tool_value),
                    None,
                    history_enabled,
                )
                .await?;
            history.push(message);
            for call in completion.tool_calls.drain(..) {
                tool_count += 1;
                let call_id = call.id;
                let description = tool_registry::definitions()
                    .iter()
                    .find(|x| {
                        x.pointer("/function/name").and_then(Value::as_str) == Some(&call.name)
                    })
                    .and_then(|x| x.pointer("/function/description").and_then(Value::as_str))
                    .unwrap_or("Reading locally collected THOTH data")
                    .to_owned();
                emit(
                    app,
                    AssistantEvent::tool(
                        request_id,
                        conversation_id,
                        "tool_started",
                        &call.name,
                        &description,
                        "running",
                        None,
                        None,
                        None,
                    ),
                );
                let identity = ClientIdentity {
                    client_id: ASSISTANT_ID.into(),
                    transport: "desktop".into(),
                };
                let tool_result = match serde_json::from_str::<Value>(&call.arguments) {
                    _ if call.arguments.len() > 64 * 1024 || call.name.len() > 128 => {
                        json!({"toolName":call.name.clone(),"error":"The model returned oversized tool arguments."})
                    }
                    Ok(arguments) if arguments.is_object() => {
                        tokio::select! {
                            _=cancel.cancelled()=>return Err(AppError::Collection("assistant request was cancelled".into())),
                            result=tokio::time::timeout(Duration::from_secs(30),tool_executor::execute(&self.database,&self.permissions,&identity,&call.name,&arguments))=>match result{
                                Ok(Ok(result))=>json!({"toolName":result.tool_name,"summary":result.summary,"data":result.data,"observedAt":result.observed_at,"qualityStatus":result.quality_status}),
                                Ok(Err(_))=>json!({"toolName":call.name,"error":"The THOTH operation could not be completed or is not permitted."}),
                                Err(_)=>json!({"toolName":call.name,"error":"The THOTH operation exceeded its 30 second limit."}),
                            }
                        }
                    }
                    _ => {
                        json!({"toolName":call.name,"error":"The model returned invalid structured arguments."})
                    }
                };
                let success = tool_result.get("error").is_none();
                let status = if success { "completed" } else { "failed" };
                let summary = tool_result
                    .get("summary")
                    .and_then(Value::as_str)
                    .map(str::to_owned)
                    .or_else(|| {
                        tool_result
                            .get("error")
                            .and_then(Value::as_str)
                            .map(str::to_owned)
                    });
                let observed = tool_result.get("observedAt").and_then(Value::as_i64);
                let quality = tool_result
                    .get("qualityStatus")
                    .and_then(Value::as_str)
                    .map(str::to_owned);
                emit(
                    app,
                    AssistantEvent::tool(
                        request_id,
                        conversation_id,
                        "tool_result",
                        &call.name,
                        &description,
                        status,
                        Some(tool_result.clone()),
                        observed,
                        quality,
                    ),
                );
                let tool_message = self
                    .save_message(
                        conversation_id,
                        "tool",
                        &tool_result.to_string(),
                        Some(&model),
                        Some(&call.name),
                        Some(&call_id),
                        None,
                        Some(&tool_result),
                        history_enabled,
                    )
                    .await?;
                history.push(tool_message);
                let _ = summary;
            }
        }
        Err(AppError::Collection(
            "assistant could not finish within the bounded tool loop".into(),
        ))
    }

    async fn save_message(
        &self,
        conversation_id: &str,
        role: &str,
        content: &str,
        model: Option<&str>,
        tool_name: Option<&str>,
        tool_call_id: Option<&str>,
        tool_calls: Option<&Value>,
        tool_data: Option<&Value>,
        history_enabled: bool,
    ) -> Result<AssistantMessage, AppError> {
        if history_enabled {
            conversation::add_message(
                &self.database,
                conversation_id,
                role,
                content,
                model,
                tool_name,
                tool_call_id,
                tool_calls,
                tool_data,
            )
            .await
        } else {
            let message = AssistantMessage {
                message_id: Uuid::new_v4().to_string(),
                conversation_id: conversation_id.into(),
                role: role.into(),
                content: content.into(),
                model_id: model.map(str::to_owned),
                tool_name: tool_name.map(str::to_owned),
                tool_call_id: tool_call_id.map(str::to_owned),
                tool_calls_json: tool_calls.map(Value::to_string),
                tool_data_json: tool_data.map(Value::to_string),
                created_at: now_rfc3339(),
            };
            self.ephemeral
                .lock()
                .await
                .entry(conversation_id.into())
                .or_default()
                .push(message.clone());
            Ok(message)
        }
    }

    pub async fn transcribe_wav(
        &self,
        wav: Vec<u8>,
        cancellation: CancellationToken,
    ) -> Result<String, AppError> {
        validate_wav(&wav)?;
        let maximum = self
            .setting("assistant_recording_limit_seconds")
            .await?
            .parse::<usize>()
            .unwrap_or(120);
        if wav.len().saturating_sub(44) > maximum.saturating_mul(32_000) {
            return Err(invalid("recording exceeds the configured duration limit"));
        }
        let temp = std::env::temp_dir().join("THOTH").join("assistant-audio");
        std::fs::create_dir_all(&temp).map_err(|_| {
            AppError::Collection("temporary recording storage is unavailable".into())
        })?;
        let file_name = format!("{}.wav", Uuid::new_v4());
        let path = temp.join(&file_name);
        std::fs::write(&path, &wav)
            .map_err(|_| AppError::Collection("temporary recording could not be created".into()))?;
        let _guard = TempAudio(path.clone());
        let bytes = std::fs::read(&path)
            .map_err(|_| AppError::Collection("temporary recording could not be read".into()))?;
        let (endpoint, key) = self.provider_connection().await?;
        let model = self.setting("assistant_whisper_model_id").await?;
        let language = self.setting("assistant_input_language").await?;
        let transcript = self
            .lemonade
            .transcribe_wav(
                &endpoint,
                &model,
                &language,
                bytes,
                key.as_deref(),
                &cancellation,
            )
            .await?;
        if self.setting("assistant_audio_retention").await? == "true" {
            self.retain_audio(
                &file_name,
                &std::fs::read(&path)
                    .map_err(|_| AppError::Collection("recording retention failed".into()))?,
            )
            .await?;
        }
        Ok(transcript.trim().to_owned())
    }

    async fn retain_audio(&self, file_name: &str, bytes: &[u8]) -> Result<(), AppError> {
        std::fs::create_dir_all(&self.retained_audio_directory)
            .map_err(|_| AppError::Collection("audio retention storage is unavailable".into()))?;
        let path = self.retained_audio_directory.join(file_name);
        std::fs::write(path, bytes)
            .map_err(|_| AppError::Collection("audio recording could not be retained".into()))?;
        sqlx::query("INSERT INTO assistant_audio_files(file_id,file_name) VALUES(?,?)")
            .bind(Uuid::new_v4().to_string())
            .bind(file_name)
            .execute(&self.database.pool)
            .await?;
        self.prune_audio().await?;
        Ok(())
    }
    async fn prune_audio(&self) -> Result<(), AppError> {
        let days = self
            .setting("assistant_retention_days")
            .await?
            .parse::<u32>()
            .unwrap_or(365);
        let rows=sqlx::query("SELECT file_id,file_name FROM assistant_audio_files WHERE created_at < strftime('%Y-%m-%dT%H:%M:%fZ','now',?)").bind(format!("-{days} days")).fetch_all(&self.database.pool).await?;
        for row in rows {
            let id: String = row.try_get("file_id")?;
            let name: String = row.try_get("file_name")?;
            if let Some(path) = retained_audio_path(&self.retained_audio_directory, &name) {
                let _ = std::fs::remove_file(path);
            }
            sqlx::query("DELETE FROM assistant_audio_files WHERE file_id=?")
                .bind(id)
                .execute(&self.database.pool)
                .await?;
        }
        Ok(())
    }
    async fn clear_retained_audio(&self) -> Result<(), AppError> {
        let names = sqlx::query_scalar::<_, String>("SELECT file_name FROM assistant_audio_files")
            .fetch_all(&self.database.pool)
            .await?;
        for name in names {
            if let Some(path) = retained_audio_path(&self.retained_audio_directory, &name) {
                let _ = std::fs::remove_file(path);
            }
        }
        sqlx::query("DELETE FROM assistant_audio_files")
            .execute(&self.database.pool)
            .await?;
        Ok(())
    }

    async fn setting(&self, key: &str) -> Result<String, AppError> {
        Ok(self.database.setting(key).await?.unwrap_or_default())
    }
}

struct TempAudio(PathBuf);
impl Drop for TempAudio {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

fn emit(app: &AppHandle, event: AssistantEvent) {
    let _ = app.emit("thoth:assistant", event);
}
impl AssistantEvent {
    fn basic(request: &str, conversation: &str, event: &str, content: Option<String>) -> Self {
        Self {
            request_id: request.into(),
            conversation_id: conversation.into(),
            event: event.into(),
            content,
            tool_name: None,
            description: None,
            status: None,
            result: None,
            observed_at: None,
            quality_status: None,
            provider: None,
            sample_rate: None,
            audio_mime: None,
            audio_chunk: None,
        }
    }
    fn tool(
        request: &str,
        conversation: &str,
        event: &str,
        name: &str,
        description: &str,
        status: &str,
        result: Option<Value>,
        observed_at: Option<i64>,
        quality_status: Option<String>,
    ) -> Self {
        Self {
            request_id: request.into(),
            conversation_id: conversation.into(),
            event: event.into(),
            content: None,
            tool_name: Some(name.into()),
            description: Some(description.into()),
            status: Some(status.into()),
            result,
            observed_at,
            quality_status,
            provider: None,
            sample_rate: None,
            audio_mime: None,
            audio_chunk: None,
        }
    }
}

pub(super) fn validate_wav(wav: &[u8]) -> Result<(), AppError> {
    if wav.len() < 46
        || wav.len() > MAX_AUDIO_BYTES
        || &wav[0..4] != b"RIFF"
        || u32::from_le_bytes([wav[4], wav[5], wav[6], wav[7]]) as usize != wav.len() - 8
        || &wav[8..12] != b"WAVE"
        || &wav[12..16] != b"fmt "
        || u32::from_le_bytes([wav[16], wav[17], wav[18], wav[19]]) != 16
        || u16::from_le_bytes([wav[20], wav[21]]) != 1
        || u16::from_le_bytes([wav[22], wav[23]]) != 1
        || u32::from_le_bytes([wav[24], wav[25], wav[26], wav[27]]) != 16_000
        || u32::from_le_bytes([wav[28], wav[29], wav[30], wav[31]]) != 32_000
        || u16::from_le_bytes([wav[32], wav[33]]) != 2
        || u16::from_le_bytes([wav[34], wav[35]]) != 16
        || &wav[36..40] != b"data"
        || u32::from_le_bytes([wav[40], wav[41], wav[42], wav[43]]) as usize != wav.len() - 44
        || (wav.len() - 44) % 2 != 0
    {
        return Err(invalid(
            "recording must be a WAV file containing mono 16 kHz PCM16 audio",
        ));
    }
    Ok(())
}
fn validate_identifier(value: &str, label: &str) -> Result<(), AppError> {
    if value.trim().is_empty() || value.len() > 128 || value.contains('\0') {
        Err(invalid(&format!("invalid {label}")))
    } else {
        Ok(())
    }
}
pub(super) fn retained_audio_path(directory: &std::path::Path, file_name: &str) -> Option<PathBuf> {
    let path = std::path::Path::new(file_name);
    let stem = path.file_stem()?.to_str()?;
    if path.file_name()?.to_str()? != file_name
        || path.extension()?.to_str()? != "wav"
        || Uuid::parse_str(stem).is_err()
    {
        return None;
    }
    Some(directory.join(file_name))
}
fn invalid(message: &str) -> AppError {
    AppError::InvalidSetting(message.to_owned())
}

pub(super) fn model_from_value(value: &Value, fallback_id: String) -> AssistantModel {
    let strings = |key: &str| -> Vec<String> {
        value
            .get(key)
            .and_then(Value::as_array)
            .map(|values| {
                values
                    .iter()
                    .filter_map(Value::as_str)
                    .map(str::to_owned)
                    .collect()
            })
            .unwrap_or_default()
    };
    let labels = strings("labels");
    let recipe = value
        .get("recipe")
        .and_then(Value::as_str)
        .map(str::to_owned);
    let (explicit_deployment, inferred_deployment) = deployment_modes(&labels, recipe.as_deref());
    let effective_deployment = explicit_deployment
        .clone()
        .or_else(|| inferred_deployment.clone());
    let capabilities = labels
        .iter()
        .filter(|label| !is_deployment_label(label))
        .cloned()
        .collect();
    AssistantModel {
        id: value
            .get("id")
            .and_then(Value::as_str)
            .unwrap_or(&fallback_id)
            .to_owned(),
        downloaded: value
            .get("downloaded")
            .and_then(Value::as_bool)
            .unwrap_or(false),
        labels,
        recipe,
        explicit_deployment,
        inferred_deployment,
        effective_deployment,
        capabilities,
        supported_backends: strings("supported_backends"),
        max_context_window: value.get("max_context_window").and_then(Value::as_u64),
        context_length: value.get("context_length").and_then(Value::as_u64),
        components: value
            .get("components")
            .and_then(Value::as_array)
            .map(|xs| xs.iter().map(sanitize_model_metadata).collect())
            .unwrap_or_default(),
        checkpoint_status: value.get("checkpoint_status").map(sanitize_model_metadata),
        recipe_options: value
            .get("recipe_options")
            .map(sanitize_model_metadata)
            .unwrap_or_else(|| json!({})),
    }
}

pub(super) fn sanitize_model_metadata(value: &Value) -> Value {
    match value {
        Value::Object(object) => Value::Object(
            object
                .iter()
                .filter(|(key, _)| {
                    !key.to_ascii_lowercase().contains("path")
                        && !key.to_ascii_lowercase().contains("checkpoint_file")
                })
                .map(|(key, value)| (key.clone(), sanitize_model_metadata(value)))
                .collect(),
        ),
        Value::Array(values) => Value::Array(values.iter().map(sanitize_model_metadata).collect()),
        Value::String(value) if looks_like_absolute_path(value) => {
            Value::String("[local path redacted]".into())
        }
        _ => value.clone(),
    }
}

fn looks_like_absolute_path(value: &str) -> bool {
    let value = value
        .trim()
        .trim_matches(['"', '\'', '`', ',', ';', ')', ']']);
    let bytes = value.as_bytes();
    (bytes.len() >= 3 && bytes[1] == b':' && matches!(bytes[2], b'\\' | b'/'))
        || (value.starts_with("\\\\") && value.len() > 4)
        || (value.starts_with('/') && value.len() > 1)
}

fn bounded_message(value: &str, max_chars: usize) -> String {
    value
        .split_whitespace()
        .map(|part| {
            if looks_like_absolute_path(part) {
                "[local path redacted]"
            } else {
                part
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
        .chars()
        .take(max_chars)
        .collect()
}

fn validate_model_id(value: &str) -> Result<(), AppError> {
    if value.trim().is_empty()
        || value.len() > 200
        || value
            .chars()
            .any(|character| matches!(character, '\n' | '\r' | '\0'))
    {
        Err(invalid("select a valid model identifier"))
    } else {
        Ok(())
    }
}

fn validate_task_type(task_type: &str) -> Result<(), AppError> {
    if matches!(task_type, "chat" | "tool_calling" | "transcription" | "tts") {
        Ok(())
    } else {
        Err(invalid("unsupported model task type"))
    }
}

fn is_deployment_label(label: &str) -> bool {
    ["chat", "transcription", "tts"]
        .iter()
        .any(|mode| label.eq_ignore_ascii_case(mode))
}

fn deployment_modes(labels: &[String], recipe: Option<&str>) -> (Option<String>, Option<String>) {
    let explicit = ["chat", "transcription", "tts"]
        .iter()
        .find(|mode| labels.iter().any(|label| label.eq_ignore_ascii_case(mode)))
        .map(|mode| (*mode).to_owned());
    let inferred = if explicit.is_none() {
        recipe.and_then(|recipe| {
            let mode = match recipe.to_ascii_lowercase().as_str() {
                "llamacpp" | "flm" | "ryzenai-llm" | "vllm" | "cloud" => "chat",
                "whispercpp" => "transcription",
                "kokoro" => "tts",
                _ => return None,
            };
            Some(mode.to_owned())
        })
    } else {
        None
    };
    (explicit, inferred)
}

pub(super) fn model_supports_task(
    labels: &[String],
    recipe: Option<&str>,
    task_type: &str,
) -> bool {
    let has = |label: &str| {
        labels
            .iter()
            .any(|candidate| candidate.eq_ignore_ascii_case(label))
    };
    let (explicit, inferred) = deployment_modes(labels, recipe);
    let deployment = explicit.or(inferred);
    match task_type {
        "chat" => deployment.as_deref() == Some("chat"),
        "tool_calling" => deployment.as_deref() == Some("chat") && has("tool-calling"),
        "transcription" => deployment.as_deref() == Some("transcription"),
        "tts" => deployment.as_deref() == Some("tts"),
        _ => false,
    }
}

pub(super) fn classify_model_failure(message: &str) -> String {
    let lower = message.to_ascii_lowercase();
    if lower.contains("device removed")
        || lower.contains("device-removed")
        || lower.contains("device_removed")
        || lower.contains("device has been removed")
    {
        "device_removed".into()
    } else if lower.contains("timeout") || lower.contains("timed out") {
        "timeout".into()
    } else if lower.contains("empty transcription") {
        "empty_transcription".into()
    } else if lower.contains("recording must be a wav") || lower.contains("invalid wav") {
        "invalid_wav".into()
    } else if lower.contains("model unavailable")
        || lower.contains("model not found")
        || lower.contains("unknown model")
        || lower.contains("http 404")
    {
        "model_unavailable".into()
    } else if lower.contains("backend") || lower.contains("execution") || lower.contains("npu") {
        "backend_execution_failure".into()
    } else if lower.contains("http ")
        || lower.contains("api response")
        || lower.contains("http_api_failure")
    {
        "http_api_failure".into()
    } else if lower.contains("404")
        || lower.contains("not supported")
        || lower.contains("unsupported")
    {
        "unsupported".into()
    } else if lower.contains("could not connect") || lower.contains("connection refused") {
        "server_unavailable".into()
    } else if lower.contains("invalid") || lower.contains("no visible response") {
        "invalid_response".into()
    } else {
        "provider_error".into()
    }
}

fn bool_text(value: bool) -> String {
    value.to_string()
}
fn validate_integer(value: &str, min: u32, max: u32, key: &str) -> Result<(), AppError> {
    if value.parse::<u32>().is_ok_and(|x| (min..=max).contains(&x)) {
        Ok(())
    } else {
        Err(invalid(&format!("{key} must be between {min} and {max}")))
    }
}
fn validate_number(value: &str, min: f32, max: f32, key: &str) -> Result<(), AppError> {
    if value
        .parse::<f32>()
        .is_ok_and(|x| x.is_finite() && (min..=max).contains(&x))
    {
        Ok(())
    } else {
        Err(invalid(&format!("{key} must be between {min} and {max}")))
    }
}
fn now_rfc3339() -> String {
    time::OffsetDateTime::now_utc()
        .format(&time::format_description::well_known::Rfc3339)
        .unwrap_or_default()
}
