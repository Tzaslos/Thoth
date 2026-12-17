use serde::Serialize;
use tauri::State;

use crate::{app::AppState, error::CommandError};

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

    state
        .database
        .set_setting(&key, &value)
        .await
        .map_err(CommandError::from)
}
