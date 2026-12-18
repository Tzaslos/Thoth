use std::{
    collections::{HashMap, HashSet},
    net::SocketAddr,
    time::Duration,
};

use axum::{
    body::Body,
    extract::{DefaultBodyLimit, Path, State},
    http::{header, HeaderMap, HeaderValue, StatusCode},
    response::{IntoResponse, Response},
    routing::{get, post},
    Json, Router,
};
use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine};
use keyring::Entry;
use reqwest::Url;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use sqlx::Row;
use sqlx::{sqlite::SqliteConnectOptions, SqlitePool};
use subtle::ConstantTimeEq;
use tokio::{
    net::TcpListener,
    sync::{Mutex, OwnedSemaphorePermit, Semaphore},
};
use uuid::Uuid;

const CAPABILITIES: &[&str] = &[
    "model.read",
    "inference.chat",
    "inference.transcription",
    "inference.tts",
];

#[derive(Debug, Clone)]
pub enum HostCommand {
    Serve,
    Status,
    Clients,
    Models,
    AllowModel {
        model_id: String,
    },
    DisallowModel {
        model_id: String,
    },
    ClientModel {
        client_id: String,
        model_id: String,
        allowed: bool,
    },
    SetCapability {
        client_id: String,
        capability: String,
        enabled: bool,
    },
    Register {
        name: String,
    },
    Revoke {
        client_id: String,
    },
    Rotate {
        client_id: String,
    },
}

#[derive(Clone)]
struct HostState {
    db: SqlitePool,
    http: reqwest::Client,
    lemonade: String,
    lemonade_key: Option<String>,
    gate: std::sync::Arc<Semaphore>,
    chat_lane: std::sync::Arc<Semaphore>,
    speech_lane: std::sync::Arc<Semaphore>,
    client_lanes: std::sync::Arc<Mutex<HashMap<String, std::sync::Arc<Semaphore>>>>,
    model_lanes: std::sync::Arc<Mutex<HashMap<String, std::sync::Arc<Semaphore>>>>,
}

#[derive(Debug, Serialize)]
struct ClientSummary {
    client_id: String,
    display_name: String,
    enabled: bool,
    capabilities: Vec<String>,
    allowed_models: Vec<String>,
    created_at: String,
    last_connection: Option<String>,
    last_request: Option<String>,
}

pub async fn run_host(command: HostCommand) -> Result<(), Box<dyn std::error::Error>> {
    let db_path =
        std::env::var("THOTH_HOST_DATABASE_PATH").unwrap_or_else(|_| dirs_fallback_host_db());
    if let Some(parent) = std::path::Path::new(&db_path).parent() {
        std::fs::create_dir_all(parent)?;
    }
    let options = SqliteConnectOptions::new()
        .filename(&db_path)
        .create_if_missing(true)
        .foreign_keys(true);
    let db = SqlitePool::connect_with(options).await?;
    initialize(&db).await?;
    match command {
        HostCommand::Register { name } => {
            let (id, token) = register(&db, &name).await?;
            println!("Client ID: {id}\nCredential (shown once): {token}\nDefault capabilities: model.read,inference.chat,inference.transcription,inference.tts\nClient model grants: none; grant each model with `thoth-host client-model {id} <model-id> on`");
            Ok(())
        }
        HostCommand::Revoke { client_id } => {
            sqlx::query(
                "UPDATE host_clients SET enabled=0, credential_hash=NULL WHERE client_id=?",
            )
            .bind(client_id)
            .execute(&db)
            .await?;
            println!("Client revoked.");
            Ok(())
        }
        HostCommand::Rotate { client_id } => {
            let token = generate_token();
            let hash = token_hash(&token);
            let changed = sqlx::query(
                "UPDATE host_clients SET credential_hash=? WHERE client_id=? AND enabled=1",
            )
            .bind(hash)
            .bind(client_id)
            .execute(&db)
            .await?
            .rows_affected();
            if changed == 0 {
                return Err("enabled client was not found".into());
            }
            println!("New credential (shown once): {token}");
            Ok(())
        }
        HostCommand::Clients => {
            let clients = list_clients(&db).await?;
            println!("{}", serde_json::to_string_pretty(&clients)?);
            Ok(())
        }
        HostCommand::Models => {
            let models = discover_host_models(&db).await?;
            println!("{}", serde_json::to_string_pretty(&models)?);
            Ok(())
        }
        HostCommand::AllowModel { model_id } => {
            validate_model_id(&model_id)?;
            sqlx::query("INSERT INTO host_model_allowlist(model_id) VALUES(?) ON CONFLICT(model_id) DO NOTHING").bind(model_id).execute(&db).await?;
            println!("Model allowed for remote clients.");
            Ok(())
        }
        HostCommand::DisallowModel { model_id } => {
            sqlx::query("DELETE FROM host_model_allowlist WHERE model_id=?")
                .bind(model_id)
                .execute(&db)
                .await?;
            println!("Model removed from the remote allowlist.");
            Ok(())
        }
        HostCommand::ClientModel {
            client_id,
            model_id,
            allowed,
        } => {
            validate_model_id(&model_id)?;
            let model_enabled: i64 =
                sqlx::query_scalar("SELECT count(*) FROM host_model_allowlist WHERE model_id=?")
                    .bind(&model_id)
                    .fetch_one(&db)
                    .await?;
            if allowed && model_enabled == 0 {
                return Err("model must first be enabled in the host allowlist".into());
            }
            let stored: Option<String> = sqlx::query_scalar(
                "SELECT allowed_models FROM host_clients WHERE client_id=? AND enabled=1",
            )
            .bind(&client_id)
            .fetch_optional(&db)
            .await?;
            let Some(stored) = stored else {
                return Err("enabled client was not found".into());
            };
            let mut models: HashSet<String> = if stored == "*" {
                HashSet::new()
            } else {
                serde_json::from_str(&stored).unwrap_or_default()
            };
            if allowed {
                models.insert(model_id);
            } else {
                models.remove(&model_id);
            }
            sqlx::query("UPDATE host_clients SET allowed_models=? WHERE client_id=?")
                .bind(serde_json::to_string(&models)?)
                .bind(client_id)
                .execute(&db)
                .await?;
            println!("Client model permission updated.");
            Ok(())
        }
        HostCommand::SetCapability {
            client_id,
            capability,
            enabled,
        } => {
            if !CAPABILITIES.contains(&capability.as_str()) {
                return Err("unsupported capability".into());
            }
            let caps: Option<String> = sqlx::query_scalar(
                "SELECT capabilities FROM host_clients WHERE client_id=? AND enabled=1",
            )
            .bind(&client_id)
            .fetch_optional(&db)
            .await?;
            let Some(caps) = caps else {
                return Err("enabled client was not found".into());
            };
            let mut grants: HashSet<String> = serde_json::from_str(&caps).unwrap_or_default();
            if enabled {
                grants.insert(capability);
            } else {
                grants.remove(&capability);
            }
            sqlx::query("UPDATE host_clients SET capabilities=? WHERE client_id=?")
                .bind(serde_json::to_string(&grants)?)
                .bind(client_id)
                .execute(&db)
                .await?;
            println!("Client capability updated.");
            Ok(())
        }
        HostCommand::Status => {
            println!(
                "THOTH Remote AI Gateway is configured for 127.0.0.1:{}; Lemonade endpoint: {}",
                host_port(),
                lemonade_endpoint()?
            );
            println!(
                "Registered client count: {}",
                sqlx::query_scalar::<_, i64>("SELECT count(*) FROM host_clients WHERE enabled=1")
                    .fetch_one(&db)
                    .await?
            );
            Ok(())
        }
        HostCommand::Serve => {
            let lemonade = lemonade_endpoint()?;
            let state = HostState {
                db,
                http: reqwest::Client::builder()
                    .connect_timeout(Duration::from_secs(5))
                    .timeout(Duration::from_secs(120))
                    .no_proxy()
                    .build()?,
                lemonade,
                lemonade_key: Entry::new("THOTH.Assistant", "lemonade_api_key")
                    .ok()
                    .and_then(|entry| entry.get_password().ok()),
                gate: std::sync::Arc::new(Semaphore::new(2)),
                chat_lane: std::sync::Arc::new(Semaphore::new(1)),
                speech_lane: std::sync::Arc::new(Semaphore::new(1)),
                client_lanes: std::sync::Arc::new(Mutex::new(HashMap::new())),
                model_lanes: std::sync::Arc::new(Mutex::new(HashMap::new())),
            };
            let router = Router::new()
                .route("/health", get(health))
                .route("/v1/health", get(health))
                .route("/api/v1/health", get(health))
                .route("/v1/models", get(models))
                .route("/v1/models/{id}", get(model_detail))
                .route("/v1/models/{id}/options", get(model_options))
                .route("/v1/chat/completions", post(chat))
                .route("/v1/audio/transcriptions", post(transcription))
                .route("/v1/audio/speech", post(speech))
                .layer(DefaultBodyLimit::max(16 * 1024 * 1024))
                .with_state(state);
            let addr = SocketAddr::from(([127, 0, 0, 1], host_port()));
            let listener = TcpListener::bind(addr).await?;
            println!("THOTH Remote AI Gateway listening only on {addr}; press Ctrl+C to stop");
            axum::serve(listener, router)
                .with_graceful_shutdown(async {
                    let _ = tokio::signal::ctrl_c().await;
                })
                .await?;
            Ok(())
        }
    }
}

fn dirs_fallback_host_db() -> String {
    let base = std::env::var("LOCALAPPDATA").unwrap_or_else(|_| ".".to_owned());
    std::path::Path::new(&base)
        .join("THOTH")
        .join("host-registry.sqlite3")
        .to_string_lossy()
        .into_owned()
}
fn host_port() -> u16 {
    std::env::var("THOTH_HOST_PORT")
        .ok()
        .and_then(|p| p.parse().ok())
        .unwrap_or(13307)
}
fn lemonade_endpoint() -> Result<String, Box<dyn std::error::Error>> {
    let endpoint = std::env::var("THOTH_LEMONADE_ENDPOINT")
        .unwrap_or_else(|_| "http://127.0.0.1:13305".into());
    let url = Url::parse(&endpoint)?;
    let host = url.host_str().unwrap_or_default();
    if url.scheme() != "http"
        || !host
            .parse::<std::net::IpAddr>()
            .is_ok_and(|ip| ip.is_loopback())
        || url.username() != ""
        || url.password().is_some()
        || !matches!(url.path(), "" | "/")
        || url.query().is_some()
        || url.fragment().is_some()
    {
        return Err("Lemonade endpoint must be plain HTTP on a numeric loopback address".into());
    }
    Ok(endpoint.trim_end_matches('/').into())
}

async fn initialize(db: &SqlitePool) -> Result<(), sqlx::Error> {
    sqlx::query("CREATE TABLE IF NOT EXISTS host_clients (client_id TEXT PRIMARY KEY, display_name TEXT NOT NULL, credential_hash TEXT, enabled INTEGER NOT NULL DEFAULT 1, capabilities TEXT NOT NULL, allowed_models TEXT NOT NULL DEFAULT '*', created_at TEXT NOT NULL DEFAULT(strftime('%Y-%m-%dT%H:%M:%fZ','now')), last_connection TEXT, last_request TEXT)").execute(db).await?;
    sqlx::query("CREATE TABLE IF NOT EXISTS host_model_allowlist (model_id TEXT PRIMARY KEY NOT NULL, allowed_at TEXT NOT NULL DEFAULT(strftime('%Y-%m-%dT%H:%M:%fZ','now')))").execute(db).await?;
    Ok(())
}
fn validate_model_id(id: &str) -> Result<(), Box<dyn std::error::Error>> {
    if id.is_empty()
        || id.len() > 200
        || id.chars().any(|c| c.is_control() || c == '/' || c == '\\')
    {
        return Err("invalid model ID".into());
    }
    Ok(())
}
async fn host_model_allowed(db: &SqlitePool, id: &str) -> Result<bool, ApiError> {
    sqlx::query_scalar::<_, i64>("SELECT count(*) FROM host_model_allowlist WHERE model_id=?")
        .bind(id)
        .fetch_one(db)
        .await
        .map(|v| v > 0)
        .map_err(|_| ApiError::internal())
}
async fn discover_host_models(db: &SqlitePool) -> Result<Vec<Value>, Box<dyn std::error::Error>> {
    let endpoint = lemonade_endpoint()?;
    let http = reqwest::Client::builder()
        .timeout(Duration::from_secs(10))
        .no_proxy()
        .build()?;
    let mut request = http.get(format!("{endpoint}/v1/models"));
    if let Some(key) = Entry::new("THOTH.Assistant", "lemonade_api_key")
        .ok()
        .and_then(|entry| entry.get_password().ok())
    {
        request = request.bearer_auth(key)
    }
    let value: Value = request.send().await?.error_for_status()?.json().await?;
    let allowed: HashSet<String> = sqlx::query_scalar("SELECT model_id FROM host_model_allowlist")
        .fetch_all(db)
        .await?
        .into_iter()
        .collect();
    Ok(value
        .get("data")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter(|m| downloaded(m))
        .map(|m| {
            let id = m.get("id").and_then(Value::as_str).unwrap_or("");
            let mut safe = sanitize_model(m.clone());
            if let Some(o) = safe.as_object_mut() {
                o.insert("remoteAllowed".into(), json!(allowed.contains(id)));
                o.insert(
                    "effectiveDeployment".into(),
                    json!(["chat", "transcription", "tts"]
                        .into_iter()
                        .find(|task| compatible(m, task))),
                );
            }
            safe
        })
        .collect())
}
fn generate_token() -> String {
    let entropy = [
        Uuid::new_v4().as_bytes().as_slice(),
        Uuid::new_v4().as_bytes().as_slice(),
    ]
    .concat();
    format!("thoth_{}", URL_SAFE_NO_PAD.encode(entropy))
}
fn token_hash(token: &str) -> String {
    format!("{:x}", Sha256::digest(token.as_bytes()))
}
async fn register(
    db: &SqlitePool,
    name: &str,
) -> Result<(String, String), Box<dyn std::error::Error>> {
    let name = name.trim();
    if name.is_empty() || name.len() > 100 || name.chars().any(char::is_control) {
        return Err("client name must be 1 to 100 printable characters".into());
    }
    let id = Uuid::new_v4().to_string();
    let token = generate_token();
    let caps = serde_json::to_string(&["model.read", "inference.chat"])?;
    sqlx::query("INSERT INTO host_clients(client_id,display_name,credential_hash,capabilities,allowed_models) VALUES(?,?,?,?, '[]')")
        .bind(&id).bind(name).bind(token_hash(&token)).bind(caps).execute(db).await?;
    Ok((id, token))
}
async fn list_clients(db: &SqlitePool) -> Result<Vec<ClientSummary>, sqlx::Error> {
    let rows = sqlx::query("SELECT client_id,display_name,enabled,capabilities,allowed_models,created_at,last_connection,last_request FROM host_clients ORDER BY created_at")
        .fetch_all(db).await?;
    rows.into_iter()
        .map(|r| {
            let cap: String = sqlx::Row::try_get(&r, "capabilities")?;
            let models: String = sqlx::Row::try_get(&r, "allowed_models")?;
            Ok(ClientSummary {
                client_id: r.try_get("client_id")?,
                display_name: r.try_get("display_name")?,
                enabled: r.try_get::<i64, _>("enabled")? != 0,
                capabilities: serde_json::from_str(&cap).unwrap_or_default(),
                allowed_models: if models == "*" {
                    vec!["*".into()]
                } else {
                    serde_json::from_str(&models).unwrap_or_default()
                },
                created_at: r.try_get("created_at")?,
                last_connection: r.try_get("last_connection")?,
                last_request: r.try_get("last_request")?,
            })
        })
        .collect()
}

#[derive(Debug, Clone)]
struct AuthClient {
    id: String,
    caps: HashSet<String>,
    models: HashSet<String>,
}
async fn authenticate(
    state: &HostState,
    headers: &HeaderMap,
    capability: &str,
) -> Result<AuthClient, ApiError> {
    let raw = headers
        .get(header::AUTHORIZATION)
        .and_then(|h| h.to_str().ok())
        .and_then(|h| h.strip_prefix("Bearer "))
        .filter(|s| !s.is_empty())
        .ok_or_else(ApiError::unauthorized)?;
    let supplied = token_hash(raw);
    let row=sqlx::query("SELECT client_id,credential_hash,capabilities,allowed_models FROM host_clients WHERE enabled=1")
        .fetch_all(&state.db).await.map_err(|_| ApiError::internal())?;
    let mut found = None;
    for r in row {
        let stored: Option<String> =
            sqlx::Row::try_get(&r, "credential_hash").map_err(|_| ApiError::internal())?;
        if let Some(stored) = stored {
            let equal = stored.as_bytes().ct_eq(supplied.as_bytes()).unwrap_u8() == 1;
            if equal {
                found = Some(r);
            }
        }
    }
    let row = found.ok_or_else(ApiError::unauthorized)?;
    let id: String = sqlx::Row::try_get(&row, "client_id").map_err(|_| ApiError::internal())?;
    if headers
        .get("x-thoth-client-id")
        .and_then(|h| h.to_str().ok())
        != Some(id.as_str())
    {
        return Err(ApiError::unauthorized());
    }
    let caps: String =
        sqlx::Row::try_get(&row, "capabilities").map_err(|_| ApiError::internal())?;
    let models: String =
        sqlx::Row::try_get(&row, "allowed_models").map_err(|_| ApiError::internal())?;
    let caps: HashSet<String> = serde_json::from_str(&caps).unwrap_or_default();
    if !caps.contains("model.read") && capability == "model.read" || !caps.contains(capability) {
        return Err(ApiError::forbidden());
    }
    let models = if models == "*" {
        HashSet::from(["*".to_string()])
    } else {
        serde_json::from_str::<Vec<String>>(&models)
            .unwrap_or_default()
            .into_iter()
            .collect()
    };
    sqlx::query("UPDATE host_clients SET last_connection=strftime('%Y-%m-%dT%H:%M:%fZ','now'),last_request=strftime('%Y-%m-%dT%H:%M:%fZ','now') WHERE client_id=?").bind(&id).execute(&state.db).await.map_err(|_|ApiError::internal())?;
    Ok(AuthClient { id, caps, models })
}

async fn lane(
    map: &Mutex<HashMap<String, std::sync::Arc<Semaphore>>>,
    key: &str,
) -> std::sync::Arc<Semaphore> {
    let mut entries = map.lock().await;
    entries
        .entry(key.to_owned())
        .or_insert_with(|| std::sync::Arc::new(Semaphore::new(1)))
        .clone()
}
async fn request_permits(
    s: &HostState,
    client: &str,
    model: &str,
    speech: bool,
) -> Result<Vec<OwnedSemaphorePermit>, ApiError> {
    let client_lane = lane(&s.client_lanes, client).await;
    let model_lane = lane(&s.model_lanes, model).await;
    let priority = if speech {
        s.speech_lane.clone()
    } else {
        s.chat_lane.clone()
    };
    let mut permits = Vec::with_capacity(4);
    let deadline = tokio::time::Instant::now() + Duration::from_secs(20);
    for semaphore in [priority, s.gate.clone(), client_lane, model_lane] {
        let remaining = deadline.saturating_duration_since(tokio::time::Instant::now());
        if remaining.is_zero() {
            return Err(ApiError::queue_timeout());
        }
        permits.push(
            tokio::time::timeout(remaining, semaphore.acquire_owned())
                .await
                .map_err(|_| ApiError::queue_timeout())?
                .map_err(|_| ApiError::unavailable())?,
        );
    }
    Ok(permits)
}

#[derive(Debug)]
struct ApiError {
    status: StatusCode,
    code: &'static str,
    message: &'static str,
}
impl ApiError {
    fn unauthorized() -> Self {
        Self {
            status: StatusCode::UNAUTHORIZED,
            code: "unauthorized",
            message: "valid client credentials are required",
        }
    }
    fn forbidden() -> Self {
        Self {
            status: StatusCode::FORBIDDEN,
            code: "forbidden",
            message: "client is not permitted to perform this operation",
        }
    }
    fn bad() -> Self {
        Self {
            status: StatusCode::BAD_REQUEST,
            code: "invalid_request",
            message: "request is invalid",
        }
    }
    fn unavailable() -> Self {
        Self {
            status: StatusCode::SERVICE_UNAVAILABLE,
            code: "upstream_unavailable",
            message: "inference service unavailable",
        }
    }
    fn internal() -> Self {
        Self {
            status: StatusCode::INTERNAL_SERVER_ERROR,
            code: "internal_error",
            message: "gateway request failed",
        }
    }
    fn not_found() -> Self {
        Self {
            status: StatusCode::NOT_FOUND,
            code: "model_not_found",
            message: "model is unavailable",
        }
    }
    fn queue_timeout() -> Self {
        Self {
            status: StatusCode::TOO_MANY_REQUESTS,
            code: "queue_timeout",
            message: "gateway queue is busy; retry shortly",
        }
    }
}
impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        (
            self.status,
            Json(json!({"error":{"code":self.code,"message":self.message}})),
        )
            .into_response()
    }
}

fn upstream_auth(request: reqwest::RequestBuilder, state: &HostState) -> reqwest::RequestBuilder {
    if let Some(key) = state.lemonade_key.as_deref().filter(|key| !key.is_empty()) {
        request.bearer_auth(key)
    } else {
        request
    }
}
async fn health(State(s): State<HostState>, headers: HeaderMap) -> Result<Json<Value>, ApiError> {
    authenticate(&s, &headers, "model.read").await?;
    let lemonade = upstream_auth(s.http.get(format!("{}/api/v1/health", s.lemonade)), &s)
        .send()
        .await
        .is_ok_and(|r| r.status().is_success());
    Ok(Json(
        json!({"status":if lemonade {"ok"} else {"lemonade_unavailable"},"gateway":"available","lemonadeAvailable":lemonade}),
    ))
}
async fn allowed_model(
    s: &HostState,
    auth: &AuthClient,
    id: &str,
    task: &str,
) -> Result<Value, ApiError> {
    if id.is_empty()
        || id.len() > 200
        || id.chars().any(|c| c.is_control() || c == '/' || c == '\\')
        || (!auth.models.contains("*") && !auth.models.contains(id))
        || !host_model_allowed(&s.db, id).await?
    {
        return Err(ApiError::not_found());
    }
    let value: Value = upstream_auth(s.http.get(format!("{}/v1/models", s.lemonade)), s)
        .send()
        .await
        .map_err(|_| ApiError::unavailable())?
        .error_for_status()
        .map_err(|_| ApiError::unavailable())?
        .json()
        .await
        .map_err(|_| ApiError::unavailable())?;
    let model = value
        .get("data")
        .and_then(Value::as_array)
        .and_then(|rows| {
            rows.iter()
                .find(|m| m.get("id").and_then(Value::as_str) == Some(id))
        })
        .cloned()
        .ok_or_else(ApiError::not_found)?;
    if !downloaded(&model) || !compatible(&model, task) {
        return Err(ApiError::not_found());
    }
    Ok(sanitize_model(model))
}
fn labels(model: &Value) -> HashSet<String> {
    model
        .get("labels")
        .or_else(|| model.pointer("/metadata/labels"))
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .map(str::to_lowercase)
        .collect()
}
fn recipe(model: &Value) -> String {
    model
        .get("recipe")
        .or_else(|| model.pointer("/metadata/recipe"))
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_lowercase()
}
fn downloaded(model: &Value) -> bool {
    model
        .get("downloaded")
        .and_then(Value::as_bool)
        .or_else(|| {
            model
                .pointer("/checkpoint_status/downloaded")
                .and_then(Value::as_bool)
        })
        .unwrap_or_else(|| {
            model
                .get("checkpoint_status")
                .and_then(Value::as_str)
                .is_some_and(|s| s.eq_ignore_ascii_case("downloaded"))
        })
}
fn compatible(model: &Value, task: &str) -> bool {
    let labels = labels(model);
    let explicit = labels
        .iter()
        .find(|l| ["chat", "transcription", "tts"].contains(&l.as_str()))
        .map(String::as_str);
    let recipe = recipe(model);
    let default = match recipe.as_str() {
        "llamacpp" | "flm" | "ryzenai-llm" | "vllm" | "cloud" => Some("chat"),
        "whispercpp" => Some("transcription"),
        "kokoro" => Some("tts"),
        _ => None,
    };
    let deployment = explicit.or(default);
    match task {
        "chat" => deployment == Some("chat"),
        "transcription" => deployment == Some("transcription"),
        "tts" => deployment == Some("tts"),
        _ => false,
    }
}
fn sanitize_model(mut model: Value) -> Value {
    fn scrub(v: &mut Value) {
        match v {
            Value::Object(m) => {
                m.retain(|k, _| {
                    !k.to_lowercase().contains("path")
                        && !k.to_lowercase().contains("directory")
                        && !k.to_lowercase().contains("credential")
                        && !k.to_lowercase().contains("token")
                        && !k.to_lowercase().contains("secret")
                        && !k.to_lowercase().contains("password")
                        && !k.to_lowercase().contains("api_key")
                        && !k.to_lowercase().contains("args")
                        && !k.to_lowercase().contains("environment")
                        && k.to_lowercase() != "env"
                        && k.to_lowercase() != "command"
                });
                for v in m.values_mut() {
                    scrub(v)
                }
            }
            Value::Array(a) => {
                for v in a {
                    scrub(v)
                }
            }
            Value::String(value) => {
                let trimmed = value
                    .trim()
                    .trim_matches(['"', '\'', '`', ',', ';', ')', ']']);
                let bytes = trimmed.as_bytes();
                let absolute =
                    (bytes.len() >= 3 && bytes[1] == b':' && matches!(bytes[2], b'\\' | b'/'))
                        || trimmed.starts_with("\\\\")
                        || trimmed.starts_with('/');
                if absolute {
                    *value = "[local path redacted]".into();
                }
            }
            _ => {}
        }
    }
    scrub(&mut model);
    model
}
async fn models(State(s): State<HostState>, headers: HeaderMap) -> Result<Json<Value>, ApiError> {
    let auth = authenticate(&s, &headers, "model.read").await?;
    let data: Value = upstream_auth(s.http.get(format!("{}/v1/models", s.lemonade)), &s)
        .send()
        .await
        .map_err(|_| ApiError::unavailable())?
        .error_for_status()
        .map_err(|_| ApiError::unavailable())?
        .json()
        .await
        .map_err(|_| ApiError::unavailable())?;
    let rows = data
        .get("data")
        .and_then(Value::as_array)
        .ok_or_else(ApiError::unavailable)?;
    let allowed: HashSet<String> = sqlx::query_scalar("SELECT model_id FROM host_model_allowlist")
        .fetch_all(&s.db)
        .await
        .map_err(|_| ApiError::internal())?
        .into_iter()
        .collect();
    let clean = rows
        .iter()
        .filter_map(|m| {
            let id = m.get("id")?.as_str()?;
            if !allowed.contains(id) || (!auth.models.contains("*") && !auth.models.contains(id)) {
                return None;
            }
            if !downloaded(m) {
                return None;
            }
            let tasks = ["chat", "transcription", "tts"]
                .into_iter()
                .filter(|t| compatible(m, t) && auth.caps.contains(&format!("inference.{t}")))
                .collect::<Vec<_>>();
            if tasks.is_empty() {
                return None;
            }
            let mut m = sanitize_model(m.clone());
            if let Some(obj) = m.as_object_mut() {
                obj.insert("thoth_effective_deployment".into(), json!(tasks.first()));
                obj.insert("thoth_capabilities".into(), json!(tasks));
            }
            Some(m)
        })
        .collect::<Vec<_>>();
    Ok(Json(json!({"object":"list","data":clean})))
}
async fn model_detail(
    State(s): State<HostState>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> Result<Json<Value>, ApiError> {
    let auth = authenticate(&s, &headers, "model.read").await?;
    let model = validate_any_model(&s, &auth, &id).await?;
    Ok(Json(model))
}
async fn model_options(
    State(s): State<HostState>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> Result<Json<Value>, ApiError> {
    let auth = authenticate(&s, &headers, "model.read").await?;
    let _ = validate_any_model(&s, &auth, &id).await?;
    let mut url =
        Url::parse(&format!("{}/v1/models/", s.lemonade)).map_err(|_| ApiError::internal())?;
    url.path_segments_mut()
        .map_err(|_| ApiError::internal())?
        .pop_if_empty()
        .push(&id)
        .push("options");
    let val = upstream_auth(s.http.get(url), &s)
        .send()
        .await
        .map_err(|_| ApiError::unavailable())?
        .error_for_status()
        .map_err(|_| ApiError::not_found())?
        .json()
        .await
        .map_err(|_| ApiError::unavailable())?;
    Ok(Json(sanitize_model(val)))
}
async fn validate_any_model(s: &HostState, auth: &AuthClient, id: &str) -> Result<Value, ApiError> {
    for task in ["chat", "transcription", "tts"] {
        if let Ok(v) = allowed_model(s, auth, id, task).await {
            return Ok(v);
        }
    }
    Err(ApiError::not_found())
}

async fn model_from_body(
    s: &HostState,
    auth: &AuthClient,
    body: &Value,
    task: &str,
) -> Result<(), ApiError> {
    let id = body
        .get("model")
        .and_then(Value::as_str)
        .ok_or_else(ApiError::bad)?;
    allowed_model(s, auth, id, task).await?;
    Ok(())
}
async fn chat(
    State(s): State<HostState>,
    headers: HeaderMap,
    body: Bytes,
) -> Result<Response, ApiError> {
    if body.len() > 2 * 1024 * 1024 {
        return Err(ApiError::bad());
    }
    let auth = authenticate(&s, &headers, "inference.chat").await?;
    let request: Value = serde_json::from_slice(&body).map_err(|_| ApiError::bad())?;
    model_from_body(&s, &auth, &request, "chat").await?;
    if request
        .get("messages")
        .and_then(Value::as_array)
        .is_none_or(|messages| messages.len() > 100)
        || request
            .get("max_tokens")
            .or_else(|| request.get("max_completion_tokens"))
            .and_then(Value::as_u64)
            .is_some_and(|v| v > 8192)
    {
        return Err(ApiError::bad());
    }
    let model = request
        .get("model")
        .and_then(Value::as_str)
        .ok_or_else(ApiError::bad)?;
    let permits = request_permits(&s, &auth.id, model, false).await?;
    let upstream = upstream_auth(
        s.http
            .post(format!("{}/v1/chat/completions", s.lemonade))
            .header(header::ACCEPT, "text/event-stream")
            .json(&request),
        &s,
    )
    .send()
    .await
    .map_err(|_| ApiError::unavailable())?;
    let status = upstream.status();
    let content_type = upstream
        .headers()
        .get(header::CONTENT_TYPE)
        .cloned()
        .unwrap_or(HeaderValue::from_static("application/json"));
    if !status.is_success() {
        let bytes = upstream.bytes().await.unwrap_or_default();
        drop(permits);
        return Ok((
            status,
            [(header::CONTENT_TYPE, content_type)],
            Body::from(bytes),
        )
            .into_response());
    }
    let stream = upstream.bytes_stream();
    let held = permits;
    let body_stream = futures_util::stream::unfold(
        (stream, held, 0usize),
        |(mut stream, held, mut sent)| async move {
            match stream.next().await {
                Some(Ok(bytes)) => {
                    sent = sent.saturating_add(bytes.len());
                    if sent > 8 * 1024 * 1024 {
                        return Some((
                            Err(std::io::Error::other("gateway response exceeded 8 MB")),
                            (stream, held, sent),
                        ));
                    }
                    Some((Ok(bytes), (stream, held, sent)))
                }
                Some(Err(error)) => Some((Err(std::io::Error::other(error)), (stream, held, sent))),
                None => None,
            }
        },
    );
    let body = Body::from_stream(body_stream);
    let mut response = Response::new(body);
    *response.status_mut() = status;
    response
        .headers_mut()
        .insert(header::CONTENT_TYPE, content_type);
    response
        .headers_mut()
        .insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    Ok(response)
}

use axum::body::Bytes;
use futures_util::StreamExt;
async fn transcription(
    State(s): State<HostState>,
    headers: HeaderMap,
    body: Bytes,
) -> Result<Response, ApiError> {
    let auth = authenticate(&s, &headers, "inference.transcription").await?;
    let ct = headers
        .get(header::CONTENT_TYPE)
        .and_then(|x| x.to_str().ok())
        .unwrap_or("");
    if !ct.starts_with("multipart/form-data;") || body.len() > 16 * 1024 * 1024 {
        return Err(ApiError::bad());
    }
    let (id, audio) = parse_transcription_multipart(ct, &body).ok_or_else(ApiError::bad)?;
    allowed_model(&s, &auth, &id, "transcription").await?;
    if !valid_wav_duration(&audio, 120) {
        return Err(ApiError::bad());
    }
    let permits = request_permits(&s, &auth.id, &id, true).await?;
    let upstream = upstream_auth(
        s.http
            .post(format!("{}/v1/audio/transcriptions", s.lemonade))
            .header(header::CONTENT_TYPE, ct)
            .body(body.to_vec()),
        &s,
    )
    .send()
    .await
    .map_err(|_| ApiError::unavailable())?;
    let status = upstream.status();
    let bytes = upstream
        .bytes()
        .await
        .map_err(|_| ApiError::unavailable())?;
    if bytes.len() > 1024 * 1024 {
        return Err(ApiError::bad());
    }
    drop(permits);
    Ok((
        status,
        [(header::CONTENT_TYPE, "application/json")],
        Body::from(bytes),
    )
        .into_response())
}
fn parse_transcription_multipart(content_type: &str, body: &[u8]) -> Option<(String, Vec<u8>)> {
    let boundary = content_type
        .split(';')
        .find_map(|part| part.trim().strip_prefix("boundary="))
        .map(|v| v.trim_matches('"'))?;
    let marker = format!("--{boundary}").into_bytes();
    let starts = body
        .windows(marker.len())
        .enumerate()
        .filter_map(|(i, w)| (w == marker).then_some(i))
        .collect::<Vec<_>>();
    let mut model = None;
    let mut audio = None;
    for (index, start) in starts.iter().enumerate() {
        let end = starts.get(index + 1).copied().unwrap_or(body.len());
        let mut part_start = start + marker.len();
        if body.get(part_start..part_start + 2) == Some(b"--") {
            continue;
        }
        if body.get(part_start..part_start + 2) == Some(b"\r\n") {
            part_start += 2
        }
        let part = &body[part_start..end];
        let Some(header_end) = part.windows(4).position(|w| w == b"\r\n\r\n") else {
            continue;
        };
        let headers = String::from_utf8_lossy(&part[..header_end]).to_ascii_lowercase();
        let content_start = part_start + header_end + 4;
        let mut content_end = end;
        if body.get(content_end.saturating_sub(2)..content_end) == Some(b"\r\n") {
            content_end -= 2
        }
        if content_start > content_end {
            return None;
        }
        if headers.contains("name=\"model\"") {
            model = Some(
                String::from_utf8_lossy(&body[content_start..content_end])
                    .trim()
                    .to_owned(),
            )
        }
        if headers.contains("name=\"file\"") {
            audio = Some(body[content_start..content_end].to_vec())
        }
    }
    let model = model.filter(|m| !m.is_empty())?;
    let audio = audio.filter(|a| !a.is_empty())?;
    Some((model, audio))
}
fn valid_wav_duration(bytes: &[u8], max_seconds: u32) -> bool {
    if bytes.len() < 44 || &bytes[..4] != b"RIFF" || &bytes[8..12] != b"WAVE" {
        return false;
    }
    let mut offset = 12usize;
    let mut byte_rate = None;
    let mut data_len = None;
    while offset + 8 <= bytes.len() {
        let size = u32::from_le_bytes(bytes[offset + 4..offset + 8].try_into().unwrap()) as usize;
        let start = offset + 8;
        let Some(end) = start.checked_add(size).filter(|end| *end <= bytes.len()) else {
            return false;
        };
        match &bytes[offset..offset + 4] {
            b"fmt " if size >= 16 => {
                byte_rate = Some(u32::from_le_bytes(
                    bytes[start + 8..start + 12].try_into().unwrap(),
                ))
            }
            b"data" => data_len = Some(size),
            _ => {}
        }
        offset = end + (size & 1);
        if offset > bytes.len() {
            return false;
        }
    }
    match (byte_rate, data_len) {
        (Some(rate), Some(size)) if rate > 0 && size > 0 => {
            (size as u64) <= rate as u64 * max_seconds as u64
        }
        _ => false,
    }
}
async fn models_for_task(
    s: &HostState,
    auth: &AuthClient,
    task: &str,
) -> Result<Vec<Value>, ApiError> {
    if !auth.caps.contains(&format!("inference.{task}")) {
        return Err(ApiError::forbidden());
    }
    let resp: Value = upstream_auth(s.http.get(format!("{}/v1/models", s.lemonade)), s)
        .send()
        .await
        .map_err(|_| ApiError::unavailable())?
        .error_for_status()
        .map_err(|_| ApiError::unavailable())?
        .json()
        .await
        .map_err(|_| ApiError::unavailable())?;
    let allowed: HashSet<String> = sqlx::query_scalar("SELECT model_id FROM host_model_allowlist")
        .fetch_all(&s.db)
        .await
        .map_err(|_| ApiError::internal())?
        .into_iter()
        .collect();
    Ok(resp
        .get("data")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter(|m| {
            m.get("id").and_then(Value::as_str).is_some_and(|id| {
                allowed.contains(id) && (auth.models.contains("*") || auth.models.contains(id))
            }) && downloaded(m)
                && compatible(m, task)
        })
        .cloned()
        .collect())
}
#[derive(Deserialize)]
struct SpeechRequest {
    model: Option<String>,
    input: String,
    voice: Option<String>,
    response_format: Option<String>,
    speed: Option<f32>,
}
async fn speech(
    State(s): State<HostState>,
    headers: HeaderMap,
    Json(request): Json<SpeechRequest>,
) -> Result<Response, ApiError> {
    let auth = authenticate(&s, &headers, "inference.tts").await?;
    if request.input.trim().is_empty()
        || request.input.len() > 10_000
        || request
            .speed
            .is_some_and(|speed| !speed.is_finite() || !(0.25..=4.0).contains(&speed))
        || request
            .response_format
            .as_deref()
            .is_some_and(|format| format != "wav")
        || request
            .voice
            .as_deref()
            .is_some_and(|voice| voice.len() > 100 || voice.chars().any(char::is_control))
    {
        return Err(ApiError::bad());
    }
    let models = models_for_task(&s, &auth, "tts").await?;
    let id = request
        .model
        .as_deref()
        .or_else(|| {
            models
                .first()
                .and_then(|m| m.get("id").and_then(Value::as_str))
        })
        .ok_or_else(ApiError::not_found)?;
    allowed_model(&s, &auth, id, "tts").await?;
    let permits = request_permits(&s, &auth.id, id, true).await?;
    let body = json!({"model":id,"input":request.input,"voice":request.voice.unwrap_or_else(||"af_heart".into()),"response_format":request.response_format.unwrap_or_else(||"wav".into()),"speed":request.speed.unwrap_or(1.0)});
    let upstream = upstream_auth(
        s.http
            .post(format!("{}/v1/audio/speech", s.lemonade))
            .json(&body),
        &s,
    )
    .send()
    .await
    .map_err(|_| ApiError::unavailable())?;
    let status = upstream.status();
    let content_type = upstream
        .headers()
        .get(header::CONTENT_TYPE)
        .cloned()
        .unwrap_or(HeaderValue::from_static("audio/wav"));
    let bytes = upstream
        .bytes()
        .await
        .map_err(|_| ApiError::unavailable())?;
    if bytes.len() > 20 * 1024 * 1024 {
        return Err(ApiError::bad());
    }
    drop(permits);
    let mut response = (status, Body::from(bytes)).into_response();
    response
        .headers_mut()
        .insert(header::CONTENT_TYPE, content_type);
    response
        .headers_mut()
        .insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    Ok(response)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn token_contains_high_entropy_and_hash_is_not_token() {
        let t = generate_token();
        assert!(t.len() > 40);
        assert_ne!(token_hash(&t), t);
    }
    #[test]
    fn only_loopback_http_is_accepted_for_lemonade() {
        std::env::set_var("THOTH_LEMONADE_ENDPOINT", "http://127.0.0.1:13305");
        assert!(lemonade_endpoint().is_ok());
        std::env::set_var("THOTH_LEMONADE_ENDPOINT", "http://0.0.0.0:13305");
        assert!(lemonade_endpoint().is_err());
        std::env::remove_var("THOTH_LEMONADE_ENDPOINT");
    }
    #[test]
    fn recipe_deployment_and_explicit_label_rules() {
        let m = |recipe: &str, labels: Vec<&str>| json!({"recipe":recipe,"labels":labels,"downloaded":true});
        assert!(compatible(&m("flm", vec!["tool-calling"]), "chat"));
        assert!(!compatible(
            &m("unknown", vec!["realtime-transcription"]),
            "transcription"
        ));
        assert!(compatible(&m("whispercpp", vec![]), "transcription"));
        assert!(!compatible(&m("flm", vec!["tts"]), "chat"));
        assert!(compatible(&m("kokoro", vec![]), "tts"));
        assert!(compatible(&m("llamacpp", vec!["tool-calling"]), "chat"));
        assert!(compatible(&m("flm", vec!["chat", "tool-calling"]), "chat"));
        assert!(!compatible(
            &m("flm", vec!["transcription", "tool-calling"]),
            "chat"
        ));
        assert!(!compatible(
            &m("unknown", vec!["chat-transcription"]),
            "transcription"
        ));
        assert!(!compatible(
            &m("unknown", vec!["realtime-transcription"]),
            "transcription"
        ));
        assert!(!compatible(&m("unknown", vec![]), "chat"));
        assert!(!compatible(&m("flm", vec!["tts"]), "chat"));
    }
    #[tokio::test]
    async fn credentials_are_hashed_and_revocation_is_immediate() {
        let db = sqlx::sqlite::SqlitePoolOptions::new()
            .max_connections(1)
            .connect("sqlite::memory:")
            .await
            .unwrap();
        initialize(&db).await.unwrap();
        let (client_id, credential) = register(&db, "Test client").await.unwrap();
        let stored: String =
            sqlx::query_scalar("SELECT credential_hash FROM host_clients WHERE client_id=?")
                .bind(&client_id)
                .fetch_one(&db)
                .await
                .unwrap();
        assert_eq!(stored, token_hash(&credential));
        assert_ne!(stored, credential);
        let model_grants: String =
            sqlx::query_scalar("SELECT allowed_models FROM host_clients WHERE client_id=?")
                .bind(&client_id)
                .fetch_one(&db)
                .await
                .unwrap();
        assert_eq!(model_grants, "[]");
        let state = HostState {
            db: db.clone(),
            http: reqwest::Client::new(),
            lemonade: "http://127.0.0.1:13305".into(),
            lemonade_key: None,
            gate: std::sync::Arc::new(Semaphore::new(2)),
            chat_lane: std::sync::Arc::new(Semaphore::new(1)),
            speech_lane: std::sync::Arc::new(Semaphore::new(1)),
            client_lanes: std::sync::Arc::new(Mutex::new(HashMap::new())),
            model_lanes: std::sync::Arc::new(Mutex::new(HashMap::new())),
        };
        let mut headers = HeaderMap::new();
        headers.insert(
            header::AUTHORIZATION,
            HeaderValue::from_str(&format!("Bearer {credential}")).unwrap(),
        );
        headers.insert(
            "x-thoth-client-id",
            HeaderValue::from_str(&client_id).unwrap(),
        );
        assert!(authenticate(&state, &headers, "inference.chat")
            .await
            .is_ok());
        let mut mismatched = headers.clone();
        mismatched.insert(
            "x-thoth-client-id",
            HeaderValue::from_static("different-client"),
        );
        assert_eq!(
            authenticate(&state, &mismatched, "inference.chat")
                .await
                .unwrap_err()
                .status,
            StatusCode::UNAUTHORIZED
        );
        let denied = serde_json::to_string(&vec!["model.read", "inference.tts"]).unwrap();
        sqlx::query("UPDATE host_clients SET capabilities=? WHERE client_id=?")
            .bind(denied)
            .bind(&client_id)
            .execute(&db)
            .await
            .unwrap();
        assert_eq!(
            authenticate(&state, &headers, "inference.chat")
                .await
                .unwrap_err()
                .status,
            StatusCode::FORBIDDEN
        );
        sqlx::query("UPDATE host_clients SET enabled=0,credential_hash=NULL WHERE client_id=?")
            .bind(&client_id)
            .execute(&db)
            .await
            .unwrap();
        assert_eq!(
            authenticate(&state, &headers, "inference.chat")
                .await
                .unwrap_err()
                .status,
            StatusCode::UNAUTHORIZED
        );
    }
    #[test]
    fn transcription_parser_extracts_selected_model_and_audio() {
        let boundary = "test-boundary";
        let mut wav = vec![0u8; 44 + 32000];
        wav[..4].copy_from_slice(b"RIFF");
        let riff_len = (wav.len() - 8) as u32;
        wav[4..8].copy_from_slice(&riff_len.to_le_bytes());
        wav[8..12].copy_from_slice(b"WAVE");
        wav[12..16].copy_from_slice(b"fmt ");
        wav[16..20].copy_from_slice(&16u32.to_le_bytes());
        wav[20..22].copy_from_slice(&1u16.to_le_bytes());
        wav[22..24].copy_from_slice(&1u16.to_le_bytes());
        wav[24..28].copy_from_slice(&16000u32.to_le_bytes());
        wav[28..32].copy_from_slice(&32000u32.to_le_bytes());
        wav[32..34].copy_from_slice(&2u16.to_le_bytes());
        wav[34..36].copy_from_slice(&16u16.to_le_bytes());
        wav[36..40].copy_from_slice(b"data");
        wav[40..44].copy_from_slice(&32000u32.to_le_bytes());
        let mut body=format!("--{boundary}\r\nContent-Disposition: form-data; name=\"model\"\r\n\r\nwhisper-model\r\n--{boundary}\r\nContent-Disposition: form-data; name=\"file\"; filename=\"voice.wav\"\r\nContent-Type: audio/wav\r\n\r\n").into_bytes();
        body.extend_from_slice(&wav);
        body.extend_from_slice(format!("\r\n--{boundary}--\r\n").as_bytes());
        let (model, audio) = parse_transcription_multipart(
            &format!("multipart/form-data; boundary={boundary}"),
            &body,
        )
        .unwrap();
        assert_eq!(model, "whisper-model");
        assert_eq!(audio, wav);
        assert!(valid_wav_duration(&audio, 120));
        assert!(!valid_wav_duration(&audio, 0));
    }
    #[test]
    fn model_metadata_redacts_local_paths_and_sensitive_configuration() {
        let safe = sanitize_model(
            json!({"id":"local-model","checkpoint":"C:\\Users\\name\\model.gguf","checkpoint_status":[{"present":true,"path":"C:\\Users\\name\\cache\\model.gguf"}],"api_key":"should-not-be-exposed","recipe_options":{"llamacpp_backend":"Vulkan","llamacpp_args":"--cache C:\\private"}}),
        );
        assert_eq!(safe["checkpoint"], "[local path redacted]");
        assert!(safe.pointer("/checkpoint_status/0/path").is_none());
        assert!(safe.get("api_key").is_none());
        assert!(safe.pointer("/recipe_options/llamacpp_args").is_none());
        assert_eq!(
            safe.pointer("/recipe_options/llamacpp_backend")
                .and_then(Value::as_str),
            Some("Vulkan")
        );
    }
}
