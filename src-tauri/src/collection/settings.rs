use std::time::Duration;

use crate::{db::Database, error::AppError};

#[derive(Debug, Clone)]
pub struct CollectionSettings {
    pub source_enabled: bool,
    pub automatic_collection: bool,
    pub selected_leagues: Vec<String>,
    pub interval: Duration,
    pub max_concurrent_requests: usize,
    pub request_timeout: Duration,
    pub retry_max_attempts: u8,
    pub contact: Option<String>,
}

impl CollectionSettings {
    pub async fn load(database: &Database) -> Result<Self, AppError> {
        let values = database
            .settings()
            .await?
            .into_iter()
            .collect::<std::collections::HashMap<_, _>>();
        let source_enabled = parse_bool(&values, "source_poe_ninja_enabled", true)?;
        let automatic_collection = parse_bool(&values, "automatic_collection", true)?;
        let interval_minutes =
            parse_number(&values, "collection_interval_minutes", 60, 60, 24 * 60)?;
        let max_concurrent_requests =
            parse_number(&values, "max_concurrent_requests", 2, 1, 2)? as usize;
        let timeout_seconds = parse_number(&values, "request_timeout_seconds", 20, 3, 120)?;
        let retry_max_attempts = parse_number(&values, "retry_max_attempts", 3, 1, 5)? as u8;
        let selected_leagues = values
            .get("selected_leagues")
            .map(String::as_str)
            .unwrap_or("[]");
        let selected_leagues: Vec<String> =
            serde_json::from_str(selected_leagues).map_err(|_| {
                AppError::InvalidSetting(
                    "selected_leagues must be a JSON array of league identifiers".into(),
                )
            })?;
        if selected_leagues.len() > 30
            || selected_leagues
                .iter()
                .any(|league| league.trim().is_empty() || league.len() > 200)
        {
            return Err(AppError::InvalidSetting(
                "selected_leagues contains an invalid league identifier".into(),
            ));
        }
        let contact = values
            .get("user_agent_contact")
            .cloned()
            .filter(|value| !value.trim().is_empty())
            .or_else(|| {
                std::env::var("THOTH_CONTACT")
                    .ok()
                    .filter(|value| !value.trim().is_empty())
            });
        if contact.as_deref().is_some_and(|value| {
            !value.is_ascii()
                || value.len() > 200
                || value
                    .bytes()
                    .any(|byte| !byte.is_ascii_graphic() && byte != b' ')
        }) {
            return Err(AppError::InvalidSetting(
                "user_agent_contact must be at most 200 ASCII characters".into(),
            ));
        }
        Ok(Self {
            source_enabled,
            automatic_collection,
            selected_leagues,
            interval: Duration::from_secs(interval_minutes as u64 * 60),
            max_concurrent_requests,
            request_timeout: Duration::from_secs(timeout_seconds as u64),
            retry_max_attempts,
            contact,
        })
    }
}

fn parse_bool(
    values: &std::collections::HashMap<String, String>,
    key: &str,
    default: bool,
) -> Result<bool, AppError> {
    match values.get(key).map(String::as_str) {
        None => Ok(default),
        Some("true") => Ok(true),
        Some("false") => Ok(false),
        Some(_) => Err(AppError::InvalidSetting(format!(
            "{key} must be true or false"
        ))),
    }
}

fn parse_number(
    values: &std::collections::HashMap<String, String>,
    key: &str,
    default: i64,
    min: i64,
    max: i64,
) -> Result<i64, AppError> {
    let value = values.get(key).map(String::as_str).unwrap_or("");
    if value.is_empty() {
        return Ok(default);
    }
    let value: i64 = value
        .parse()
        .map_err(|_| AppError::InvalidSetting(format!("{key} must be an integer")))?;
    if !(min..=max).contains(&value) {
        return Err(AppError::InvalidSetting(format!(
            "{key} must be between {min} and {max}"
        )));
    }
    Ok(value)
}
