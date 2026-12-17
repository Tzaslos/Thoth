use serde::Serialize;
use tauri::State;

use crate::{
    app::AppState,
    db::{CollectionStatus, DataSourceHealth},
    error::{AppError, CommandError},
    sources::{League, MarketCategory},
};

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AppInfo {
    version: &'static str,
    database_path: String,
    deployment_mode: String,
    log_level: String,
}

#[derive(Debug, Serialize)]
pub struct Setting {
    key: String,
    value: String,
}

fn command_error(error: AppError) -> CommandError {
    error.into()
}

#[tauri::command]
pub fn get_app_info(state: State<'_, AppState>) -> AppInfo {
    AppInfo {
        version: env!("CARGO_PKG_VERSION"),
        database_path: state.config.database_path().display().to_string(),
        deployment_mode: state.config.deployment_mode().to_owned(),
        log_level: state.config.log_level().to_owned(),
    }
}

#[tauri::command]
pub async fn get_settings(state: State<'_, AppState>) -> Result<Vec<Setting>, CommandError> {
    let rows = state
        .database
        .settings()
        .await
        .map_err(CommandError::from)?;
    Ok(rows
        .into_iter()
        .map(|(key, value)| Setting { key, value })
        .collect())
}

#[tauri::command]
pub async fn update_setting(
    key: String,
    value: String,
    state: State<'_, AppState>,
) -> Result<(), CommandError> {
    let valid_key = !key.is_empty()
        && key.len() <= 80
        && key
            .bytes()
            .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'_');
    if !valid_key {
        return Err(CommandError::from(crate::error::AppError::InvalidSetting(
            "key must use lowercase letters, digits, and underscores (1–80 characters)".into(),
        )));
    }
    if value.len() > 4096 || value.contains('\0') {
        return Err(CommandError::from(crate::error::AppError::InvalidSetting(
            "value must be at most 4096 bytes and contain no null character".into(),
        )));
    }
    if key == "log_level" && !matches!(value.as_str(), "error" | "warn" | "info" | "debug") {
        return Err(CommandError::from(crate::error::AppError::InvalidSetting(
            "log_level must be error, warn, info, or debug".into(),
        )));
    }
    if key == "deployment_mode" && !matches!(value.as_str(), "standalone" | "central" | "hybrid") {
        return Err(CommandError::from(crate::error::AppError::InvalidSetting(
            "deployment_mode must be standalone, central, or hybrid".into(),
        )));
    }
    if matches!(
        key.as_str(),
        "source_poe_ninja_enabled" | "automatic_collection"
    ) && !matches!(value.as_str(), "true" | "false")
    {
        return Err(command_error(AppError::InvalidSetting(format!(
            "{key} must be true or false"
        ))));
    }
    let range = match key.as_str() {
        "collection_interval_minutes" => Some((60, 1440)),
        "max_concurrent_requests" => Some((1, 2)),
        "request_timeout_seconds" => Some((3, 120)),
        "retry_max_attempts" => Some((1, 5)),
        _ => None,
    };
    if let Some((minimum, maximum)) = range {
        let parsed = value.parse::<i64>().ok();
        if !parsed.is_some_and(|number| (minimum..=maximum).contains(&number)) {
            return Err(command_error(AppError::InvalidSetting(format!(
                "{key} must be between {minimum} and {maximum}"
            ))));
        }
    }
    if key == "selected_leagues" {
        let leagues = serde_json::from_str::<Vec<String>>(&value).ok();
        if !leagues.is_some_and(|leagues| {
            leagues.len() <= 30
                && leagues
                    .iter()
                    .all(|league| !league.trim().is_empty() && league.len() <= 200)
        }) {
            return Err(command_error(AppError::InvalidSetting(
                "selected_leagues must be a JSON array of at most 30 valid league identifiers"
                    .into(),
            )));
        }
    }
    if key == "user_agent_contact"
        && (!value.is_ascii()
            || value.len() > 200
            || value
                .bytes()
                .any(|byte| !byte.is_ascii_graphic() && byte != b' '))
    {
        return Err(command_error(AppError::InvalidSetting(
            "user_agent_contact must be at most 200 ASCII characters".into(),
        )));
    }

    state
        .database
        .set_setting(&key, &value)
        .await
        .map_err(command_error)
}

#[tauri::command]
pub async fn get_leagues(state: State<'_, AppState>) -> Result<Vec<League>, CommandError> {
    state.database.leagues(false).await.map_err(command_error)
}

#[tauri::command]
pub async fn get_market_categories(
    state: State<'_, AppState>,
) -> Result<Vec<MarketCategory>, CommandError> {
    state
        .database
        .market_categories(false)
        .await
        .map_err(command_error)
}

#[tauri::command]
pub async fn set_market_category_enabled(
    category_id: String,
    enabled: bool,
    state: State<'_, AppState>,
) -> Result<(), CommandError> {
    if category_id.len() > 80
        || !category_id
            .bytes()
            .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'_')
    {
        return Err(command_error(AppError::InvalidSetting(
            "invalid category identifier".into(),
        )));
    }
    state
        .database
        .set_category_enabled(&category_id, enabled)
        .await
        .map_err(command_error)
}

#[tauri::command(rename_all = "camelCase")]
pub async fn start_market_collection(
    league_id: Option<String>,
    category_id: Option<String>,
    state: State<'_, AppState>,
) -> Result<String, CommandError> {
    state
        .collector
        .start_manual(crate::collection::CollectionRequest {
            league_id,
            category_id,
        })
        .await
        .map_err(command_error)
}

#[tauri::command(rename_all = "camelCase")]
pub async fn cancel_market_collection(
    run_id: String,
    state: State<'_, AppState>,
) -> Result<bool, CommandError> {
    Ok(state.collector.cancel_manual(&run_id).await)
}

#[tauri::command]
pub async fn get_collection_status(
    state: State<'_, AppState>,
) -> Result<CollectionStatus, CommandError> {
    state
        .database
        .collection_status()
        .await
        .map_err(command_error)
}

#[tauri::command]
pub async fn get_data_source_health(
    state: State<'_, AppState>,
) -> Result<DataSourceHealth, CommandError> {
    state.database.source_health().await.map_err(command_error)
}
