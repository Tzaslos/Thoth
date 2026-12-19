use serde::Serialize;
use tauri::State;

use crate::{
    analytics::{
        AnalyticsCounts, AnalyticsCurrencyCandidate, AnalyticsItemCandidate, AnalyticsService,
        CurrencyAnalytics, CurrencyHistoryRecord, ItemAnalytics, PriceHistoryRecord,
        RetentionPreview, RetentionResult,
    },
    app::AppState,
    assistant::{
        AssistantMessage, AssistantModel, AssistantModelCapability, AssistantModelDetails,
        AssistantSetting, AssistantTaskCapability, AssistantTtsTestResponse, Conversation,
    },
    conversion::{ConversionService, CurrencyOption, HistoricalValuation, ItemValuation},
    dashboard::{
        DashboardActivity, DashboardCurrency, DashboardMovers, DashboardService, DashboardSummary,
    },
    db::{CollectionStatus, DataSourceHealth},
    error::{AppError, CommandError},
    market_explorer::{
        MarketExplorerFilters, MarketExplorerPage, MarketExplorerService, MarketItemAttributes,
        MarketItemDetail,
    },
    sources::{League, MarketCategory},
};

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AppInfo {
    version: &'static str,
    release_designation: &'static str,
    source_commit: &'static str,
    build_date_utc: &'static str,
    target_architecture: &'static str,
    database_path: String,
    deployment_mode: String,
    log_level: String,
}

#[derive(Debug, Serialize)]
pub struct Setting {
    key: String,
    value: String,
}

#[derive(Debug, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CompareMarketItemInput {
    pub item_id: String,
    pub league_id: String,
    pub category_id: String,
}
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MarketItemComparison {
    pub valuation: Option<crate::conversion::ItemValuation>,
    pub analytics: crate::analytics::ItemAnalytics,
}

#[tauri::command]
pub async fn compare_market_items(
    items: Vec<CompareMarketItemInput>,
    currency_id: Option<String>,
    state: State<'_, AppState>,
) -> Result<Vec<MarketItemComparison>, CommandError> {
    if items.is_empty() || items.len() > 10 {
        return Err(command_error(AppError::InvalidSetting(
            "select between one and ten market items".into(),
        )));
    }
    let conversion = ConversionService::new(state.database.clone());
    let analytics = AnalyticsService::new(state.database.clone());
    let mut output = Vec::new();
    for item in items {
        let valuation = conversion
            .current_valuation(
                &item.item_id,
                &item.league_id,
                &item.category_id,
                currency_id.as_deref(),
            )
            .await
            .map_err(command_error)?;
        let metrics = analytics
            .item_analytics(&item.item_id, &item.league_id, &item.category_id, 30, 7)
            .await
            .map_err(command_error)?;
        output.push(MarketItemComparison {
            valuation,
            analytics: metrics,
        });
    }
    Ok(output)
}

fn command_error(error: AppError) -> CommandError {
    error.into()
}

#[tauri::command]
pub fn get_app_info(state: State<'_, AppState>) -> AppInfo {
    AppInfo {
        version: env!("CARGO_PKG_VERSION"),
        release_designation: env!("THOTH_RELEASE_DESIGNATION"),
        source_commit: env!("THOTH_BUILD_COMMIT"),
        build_date_utc: env!("THOTH_BUILD_DATE_UTC"),
        target_architecture: env!("THOTH_TARGET_ARCHITECTURE"),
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
pub async fn list_watchlists(
    state: State<'_, AppState>,
) -> Result<Vec<crate::watchlists::Watchlist>, CommandError> {
    crate::watchlists::WatchlistService::new(state.database.clone())
        .list(true)
        .await
        .map_err(command_error)
}

#[tauri::command]
pub async fn get_watchlist_entries(
    watchlist_id: String,
    league_id: Option<String>,
    currency_id: Option<String>,
    include_removed: Option<bool>,
    state: State<'_, AppState>,
) -> Result<Vec<crate::watchlists::WatchlistEntry>, CommandError> {
    crate::watchlists::WatchlistService::new(state.database.clone())
        .entries(
            &watchlist_id,
            league_id.as_deref(),
            currency_id.as_deref(),
            include_removed.unwrap_or(false),
        )
        .await
        .map_err(command_error)
}

#[tauri::command]
pub async fn get_watchlist_portfolio_summary(
    watchlist_id: String,
    league_id: Option<String>,
    currency_id: Option<String>,
    state: State<'_, AppState>,
) -> Result<crate::watchlists::PortfolioSummary, CommandError> {
    crate::watchlists::WatchlistService::new(state.database.clone())
        .current_analytics(&watchlist_id, league_id.as_deref(), currency_id.as_deref())
        .await
        .map_err(command_error)
}

#[tauri::command]
pub async fn get_watchlist_historical_performance(
    watchlist_id: String,
    league_id: String,
    currency_id: String,
    from: i64,
    to: i64,
    membership_mode: String,
    state: State<'_, AppState>,
) -> Result<Vec<crate::watchlists::PortfolioHistoryPoint>, CommandError> {
    crate::watchlists::WatchlistService::new(state.database.clone())
        .historical_analytics(
            &watchlist_id,
            &league_id,
            &currency_id,
            from,
            to,
            &membership_mode,
        )
        .await
        .map_err(command_error)
}

#[tauri::command]
pub async fn create_watchlist(
    name: String,
    description: Option<String>,
    preferred_currency_id: Option<String>,
    notes: Option<String>,
    state: State<'_, AppState>,
) -> Result<String, CommandError> {
    crate::watchlists::WatchlistService::new(state.database.clone())
        .create(
            &name,
            description.as_deref(),
            preferred_currency_id.as_deref(),
            notes.as_deref(),
            None,
            "desktop",
        )
        .await
        .map_err(command_error)
}

#[tauri::command]
pub async fn update_watchlist(
    watchlist_id: String,
    name: Option<String>,
    description: Option<String>,
    preferred_currency_id: Option<String>,
    notes: Option<String>,
    archived: Option<bool>,
    delete: Option<bool>,
    state: State<'_, AppState>,
) -> Result<(), CommandError> {
    crate::watchlists::WatchlistService::new(state.database.clone())
        .update(
            &watchlist_id,
            name.as_deref(),
            description.as_deref(),
            preferred_currency_id.as_deref(),
            notes.as_deref(),
            archived,
            delete.unwrap_or(false),
            None,
            "desktop",
        )
        .await
        .map_err(command_error)
}

#[tauri::command]
pub async fn add_watchlist_item(
    watchlist_id: String,
    item_id: String,
    league_id: String,
    category_id: String,
    notes: Option<String>,
    target_price: Option<f64>,
    target_currency_id: Option<String>,
    target_percentage: Option<f64>,
    state: State<'_, AppState>,
) -> Result<String, CommandError> {
    crate::watchlists::WatchlistService::new(state.database.clone())
        .add_entry(
            &watchlist_id,
            &item_id,
            &league_id,
            &category_id,
            notes.as_deref(),
            target_price,
            target_currency_id.as_deref(),
            target_percentage,
            None,
            "desktop",
        )
        .await
        .map_err(command_error)
}

#[tauri::command]
pub async fn update_watchlist_entry(
    entry_id: String,
    notes: Option<String>,
    target_price: Option<f64>,
    target_currency_id: Option<String>,
    enabled: Option<bool>,
    remove: Option<bool>,
    state: State<'_, AppState>,
) -> Result<(), CommandError> {
    crate::watchlists::WatchlistService::new(state.database.clone())
        .edit_entry(
            &entry_id,
            notes.as_deref(),
            target_price.map(Some),
            target_currency_id.as_deref().map(Some),
            enabled,
            remove.unwrap_or(false),
            None,
            "desktop",
        )
        .await
        .map_err(command_error)
}

#[tauri::command]
pub async fn transfer_watchlist_item(
    entry_id: String,
    target_watchlist_id: String,
    copy: Option<bool>,
    state: State<'_, AppState>,
) -> Result<String, CommandError> {
    crate::watchlists::WatchlistService::new(state.database.clone())
        .transfer_entry(
            &entry_id,
            &target_watchlist_id,
            copy.unwrap_or(false),
            None,
            "desktop",
        )
        .await
        .map_err(command_error)
}

#[tauri::command]
pub async fn get_watchlist_alert_events(
    watchlist_id: Option<String>,
    unacknowledged_only: Option<bool>,
    limit: Option<u32>,
    state: State<'_, AppState>,
) -> Result<Vec<crate::watchlists::AlertEvent>, CommandError> {
    crate::watchlists::WatchlistService::new(state.database.clone())
        .alert_events(
            watchlist_id.as_deref(),
            unacknowledged_only.unwrap_or(false),
            limit.unwrap_or(100),
        )
        .await
        .map_err(command_error)
}

#[tauri::command]
pub async fn get_watchlist_alert_rules(
    watchlist_id: Option<String>,
    state: State<'_, AppState>,
) -> Result<Vec<crate::watchlists::AlertRule>, CommandError> {
    crate::watchlists::WatchlistService::new(state.database.clone())
        .alert_rules(watchlist_id.as_deref())
        .await
        .map_err(command_error)
}

#[tauri::command]
pub async fn update_watchlist_alert_rule(
    rule_id: String,
    enabled: Option<bool>,
    delete: Option<bool>,
    threshold_value: Option<f64>,
    threshold_currency_id: Option<String>,
    comparison_window_days: Option<u32>,
    state: State<'_, AppState>,
) -> Result<(), CommandError> {
    crate::watchlists::WatchlistService::new(state.database.clone())
        .update_rule(
            &rule_id,
            enabled,
            delete.unwrap_or(false),
            threshold_value,
            threshold_currency_id.as_deref(),
            comparison_window_days,
            None,
            "desktop",
        )
        .await
        .map_err(command_error)
}

#[tauri::command]
pub async fn acknowledge_watchlist_alerts(
    event_ids: Vec<String>,
    state: State<'_, AppState>,
) -> Result<(), CommandError> {
    crate::watchlists::WatchlistService::new(state.database.clone())
        .acknowledge(&event_ids, None, "desktop")
        .await
        .map_err(command_error)
}

#[tauri::command]
pub async fn create_watchlist_alert_rule(
    entry_id: String,
    rule_type: String,
    threshold_value: f64,
    threshold_currency_id: Option<String>,
    comparison_window_days: Option<u32>,
    state: State<'_, AppState>,
) -> Result<String, CommandError> {
    crate::watchlists::WatchlistService::new(state.database.clone())
        .create_rule(
            &entry_id,
            &rule_type,
            threshold_value,
            threshold_currency_id.as_deref(),
            comparison_window_days,
            None,
            "desktop",
        )
        .await
        .map_err(command_error)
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
    if key.starts_with("assistant_") {
        return Err(command_error(AppError::InvalidSetting(
            "use the Assistant settings interface to validate assistant preferences".into(),
        )));
    }
    if key.starts_with("appearance_") && !valid_appearance_setting(&key, &value) {
        return Err(command_error(AppError::InvalidSetting(
            "appearance setting has an unsupported value".into(),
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
    if key == "history_retention_unit"
        && !matches!(value.as_str(), "unlimited" | "days" | "months" | "years")
    {
        return Err(command_error(AppError::InvalidSetting(
            "history_retention_unit must be unlimited, days, months, or years".into(),
        )));
    }
    if key == "history_retention_amount"
        && !value
            .parse::<u32>()
            .is_ok_and(|amount| (1..=3650).contains(&amount))
    {
        return Err(command_error(AppError::InvalidSetting(
            "history_retention_amount must be between 1 and 3650".into(),
        )));
    }
    if key == "security_audit_retention_days"
        && !value
            .parse::<u32>()
            .is_ok_and(|days| (7..=3650).contains(&days))
    {
        return Err(command_error(AppError::InvalidSetting(
            "security_audit_retention_days must be between 7 and 3650".into(),
        )));
    }
    if key == "ai_network_mode"
        && !matches!(value.as_str(), "disabled" | "ask" | "approved_sources")
    {
        return Err(command_error(AppError::InvalidSetting(
            "ai_network_mode must be disabled, ask, or approved_sources".into(),
        )));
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

fn valid_appearance_setting(key: &str, value: &str) -> bool {
    match key {
        "appearance_mode" => matches!(value, "dark" | "light" | "system"),
        "appearance_preset" => matches!(
            value,
            "thoth-classic"
                | "obsidian"
                | "midnight"
                | "amethyst"
                | "ember"
                | "ivory"
                | "arctic"
                | "sandstone"
                | "custom"
        ),
        "appearance_accent"
        | "appearance_custom_background_dark"
        | "appearance_custom_surface_dark"
        | "appearance_custom_surface_elevated_dark"
        | "appearance_custom_border_dark"
        | "appearance_custom_background_light"
        | "appearance_custom_surface_light"
        | "appearance_custom_surface_elevated_light"
        | "appearance_custom_border_light" => {
            value.is_empty()
                || (value.len() == 7
                    && value.starts_with('#')
                    && value[1..].bytes().all(|byte| byte.is_ascii_hexdigit()))
        }
        "appearance_density" => matches!(value, "comfortable" | "compact"),
        "appearance_radius" => matches!(value, "square" | "slightly-rounded" | "rounded"),
        "appearance_sidebar" => matches!(value, "expanded" | "collapsed"),
        _ => false,
    }
}

#[cfg(test)]
mod appearance_setting_tests {
    use super::valid_appearance_setting;

    #[test]
    fn validates_appearance_enums_and_presets() {
        assert!(valid_appearance_setting("appearance_mode", "system"));
        assert!(!valid_appearance_setting("appearance_mode", "auto"));
        assert!(valid_appearance_setting("appearance_preset", "sandstone"));
        assert!(valid_appearance_setting("appearance_preset", "custom"));
        assert!(!valid_appearance_setting("appearance_preset", "unknown"));
        assert!(valid_appearance_setting("appearance_density", "compact"));
        assert!(valid_appearance_setting(
            "appearance_radius",
            "slightly-rounded"
        ));
        assert!(valid_appearance_setting("appearance_sidebar", "collapsed"));
    }

    #[test]
    fn appearance_colours_accept_empty_or_six_digit_hex_only() {
        assert!(valid_appearance_setting("appearance_accent", ""));
        assert!(valid_appearance_setting(
            "appearance_custom_background_light",
            "#a1B2c3"
        ));
        assert!(!valid_appearance_setting("appearance_accent", "red"));
        assert!(!valid_appearance_setting("appearance_accent", "#123"));
        assert!(!valid_appearance_setting("appearance_accent", "#12345678"));
        assert!(!valid_appearance_setting("appearance_unknown", "#123456"));
    }
}

#[tauri::command]
pub async fn assistant_get_settings(
    state: State<'_, AppState>,
) -> Result<Vec<AssistantSetting>, CommandError> {
    state.assistant.settings().await.map_err(command_error)
}

#[tauri::command(rename_all = "camelCase")]
pub async fn assistant_update_setting(
    key: String,
    value: String,
    state: State<'_, AppState>,
) -> Result<(), CommandError> {
    state
        .assistant
        .update_setting(&key, &value)
        .await
        .map_err(command_error)
}

#[tauri::command(rename_all = "camelCase")]
pub fn assistant_store_secret(
    account: String,
    secret: String,
    state: State<'_, AppState>,
) -> Result<(), CommandError> {
    state
        .assistant
        .store_secret(&account, &secret)
        .map_err(command_error)
}

#[tauri::command(rename_all = "camelCase")]
pub fn assistant_remove_secret(
    account: String,
    state: State<'_, AppState>,
) -> Result<(), CommandError> {
    state
        .assistant
        .remove_secret(&account)
        .map_err(command_error)
}

#[tauri::command]
pub async fn assistant_get_models(
    state: State<'_, AppState>,
) -> Result<Vec<AssistantModel>, CommandError> {
    state.assistant.models().await.map_err(command_error)
}

#[tauri::command(rename_all = "camelCase")]
pub async fn assistant_get_model_details(
    model_id: String,
    state: State<'_, AppState>,
) -> Result<AssistantModelDetails, CommandError> {
    state
        .assistant
        .model_details(&model_id)
        .await
        .map_err(command_error)
}

#[tauri::command(rename_all = "camelCase")]
pub async fn assistant_refresh_models(
    state: State<'_, AppState>,
) -> Result<Vec<AssistantModel>, CommandError> {
    state
        .assistant
        .refresh_models()
        .await
        .map_err(command_error)
}

#[tauri::command(rename_all = "camelCase")]
pub async fn assistant_get_model_task_capability(
    model_id: String,
    task_type: String,
    state: State<'_, AppState>,
) -> Result<AssistantTaskCapability, CommandError> {
    state
        .assistant
        .task_capability(&model_id, &task_type)
        .await
        .map_err(command_error)
}

#[tauri::command(rename_all = "camelCase")]
pub async fn assistant_test_transcription(
    model_id: String,
    wav_base64: String,
    state: State<'_, AppState>,
) -> Result<AssistantTaskCapability, CommandError> {
    if wav_base64.len() > 1_000_000 {
        return Err(command_error(AppError::InvalidSetting(
            "transcription test recording must be 15 seconds or shorter".into(),
        )));
    }
    let wav = base64::Engine::decode(
        &base64::engine::general_purpose::STANDARD,
        wav_base64.as_bytes(),
    )
    .map_err(|_| {
        command_error(AppError::InvalidSetting(
            "recording audio encoding is invalid".into(),
        ))
    })?;
    state
        .assistant
        .test_transcription(&model_id, wav)
        .await
        .map_err(command_error)
}

#[tauri::command(rename_all = "camelCase")]
pub async fn assistant_test_tts(
    model_id: String,
    state: State<'_, AppState>,
) -> Result<AssistantTtsTestResponse, CommandError> {
    state
        .assistant
        .test_tts(&model_id)
        .await
        .map_err(command_error)
}

#[tauri::command]
pub async fn assistant_test_connection(
    state: State<'_, AppState>,
) -> Result<serde_json::Value, CommandError> {
    state.assistant.health().await.map_err(command_error)
}

#[tauri::command(rename_all = "camelCase")]
pub async fn assistant_test_tool_calling(
    model_id: String,
    state: State<'_, AppState>,
) -> Result<AssistantModelCapability, CommandError> {
    state
        .assistant
        .test_tool_calling(&model_id)
        .await
        .map_err(command_error)
}

#[tauri::command(rename_all = "camelCase")]
pub async fn assistant_get_tool_calling_capability(
    model_id: String,
    state: State<'_, AppState>,
) -> Result<Option<AssistantModelCapability>, CommandError> {
    state
        .assistant
        .capability(&model_id)
        .await
        .map_err(command_error)
}

#[tauri::command]
pub async fn assistant_list_conversations(
    state: State<'_, AppState>,
) -> Result<Vec<Conversation>, CommandError> {
    state.assistant.conversations().await.map_err(command_error)
}

#[tauri::command]
pub async fn assistant_new_conversation(
    state: State<'_, AppState>,
) -> Result<String, CommandError> {
    state
        .assistant
        .new_conversation()
        .await
        .map_err(command_error)
}

#[tauri::command(rename_all = "camelCase")]
pub async fn assistant_get_messages(
    conversation_id: String,
    state: State<'_, AppState>,
) -> Result<Vec<AssistantMessage>, CommandError> {
    state
        .assistant
        .messages(&conversation_id)
        .await
        .map_err(command_error)
}

#[tauri::command(rename_all = "camelCase")]
pub async fn assistant_rename_conversation(
    conversation_id: String,
    title: String,
    state: State<'_, AppState>,
) -> Result<(), CommandError> {
    state
        .assistant
        .rename_conversation(&conversation_id, &title)
        .await
        .map_err(command_error)
}

#[tauri::command(rename_all = "camelCase")]
pub async fn assistant_delete_conversation(
    conversation_id: String,
    state: State<'_, AppState>,
) -> Result<(), CommandError> {
    state
        .assistant
        .delete_conversation(&conversation_id)
        .await
        .map_err(command_error)
}

#[tauri::command]
pub async fn assistant_clear_history(state: State<'_, AppState>) -> Result<(), CommandError> {
    state.assistant.clear_history().await.map_err(command_error)
}

#[tauri::command(rename_all = "camelCase")]
pub async fn assistant_send_message(
    request_id: String,
    conversation_id: String,
    content: String,
    app: tauri::AppHandle,
    state: State<'_, AppState>,
) -> Result<(), CommandError> {
    state
        .assistant
        .send_message(&app, &request_id, &conversation_id, &content)
        .await
        .map_err(command_error)
}

#[tauri::command(rename_all = "camelCase")]
pub async fn assistant_cancel(
    request_id: String,
    state: State<'_, AppState>,
) -> Result<bool, CommandError> {
    Ok(state.assistant.cancel(&request_id).await)
}

#[tauri::command]
pub async fn assistant_transcribe_wav(
    wav_base64: String,
    state: State<'_, AppState>,
) -> Result<String, CommandError> {
    if wav_base64.len() > 22 * 1024 * 1024 {
        return Err(command_error(AppError::InvalidSetting(
            "recording exceeds the maximum supported size".into(),
        )));
    }
    let wav = base64::Engine::decode(
        &base64::engine::general_purpose::STANDARD,
        wav_base64.as_bytes(),
    )
    .map_err(|_| {
        command_error(AppError::InvalidSetting(
            "recording audio encoding is invalid".into(),
        ))
    })?;
    state
        .assistant
        .transcribe_wav(wav, tokio_util::sync::CancellationToken::new())
        .await
        .map_err(command_error)
}

#[tauri::command(rename_all = "camelCase")]
pub async fn assistant_speak(
    request_id: String,
    text: String,
    state: State<'_, AppState>,
) -> Result<crate::voice::AudioResponse, CommandError> {
    state
        .voice
        .speak(&request_id, &text)
        .await
        .map_err(command_error)
}

#[tauri::command(rename_all = "camelCase")]
pub async fn assistant_stop_speech(
    request_id: String,
    state: State<'_, AppState>,
) -> Result<bool, CommandError> {
    Ok(state.voice.cancel(&request_id).await)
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
            category_ids: None,
            security_context: None,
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

#[tauri::command(rename_all = "camelCase")]
pub async fn get_analytics_items(
    league_id: String,
    category_id: String,
    search: Option<String>,
    limit: Option<u32>,
    state: State<'_, AppState>,
) -> Result<Vec<AnalyticsItemCandidate>, CommandError> {
    AnalyticsService::new(state.database.clone())
        .items(
            &league_id,
            &category_id,
            search.as_deref().unwrap_or(""),
            limit.unwrap_or(100),
        )
        .await
        .map_err(command_error)
}

#[tauri::command(rename_all = "camelCase")]
pub async fn get_analytics_currencies(
    league_id: String,
    category_id: String,
    search: Option<String>,
    limit: Option<u32>,
    state: State<'_, AppState>,
) -> Result<Vec<AnalyticsCurrencyCandidate>, CommandError> {
    AnalyticsService::new(state.database.clone())
        .currencies(
            &league_id,
            &category_id,
            search.as_deref().unwrap_or(""),
            limit.unwrap_or(100),
        )
        .await
        .map_err(command_error)
}

#[tauri::command]
pub async fn get_analytics_counts(
    state: State<'_, AppState>,
) -> Result<AnalyticsCounts, CommandError> {
    let (price_snapshot_count, currency_snapshot_count) = state
        .database
        .history_record_counts()
        .await
        .map_err(command_error)?;
    Ok(AnalyticsCounts {
        price_snapshot_count,
        currency_snapshot_count,
    })
}

#[tauri::command(rename_all = "camelCase")]
pub async fn get_item_analytics(
    item_id: String,
    league_id: String,
    category_id: String,
    chart_days: Option<u32>,
    configurable_average_days: Option<u32>,
    state: State<'_, AppState>,
) -> Result<ItemAnalytics, CommandError> {
    AnalyticsService::new(state.database.clone())
        .item_analytics(
            &item_id,
            &league_id,
            &category_id,
            chart_days.unwrap_or(30),
            configurable_average_days.unwrap_or(7),
        )
        .await
        .map_err(command_error)
}

#[tauri::command(rename_all = "camelCase")]
pub async fn get_currency_analytics(
    currency_id: String,
    league_id: String,
    category_id: String,
    chart_days: Option<u32>,
    rolling_average_days: Option<u32>,
    state: State<'_, AppState>,
) -> Result<CurrencyAnalytics, CommandError> {
    AnalyticsService::new(state.database.clone())
        .currency_analytics(
            &currency_id,
            &league_id,
            &category_id,
            chart_days.unwrap_or(30),
            rolling_average_days.unwrap_or(7),
        )
        .await
        .map_err(command_error)
}

#[tauri::command(rename_all = "camelCase")]
pub async fn get_price_history(
    item_id: String,
    league_id: String,
    category_id: Option<String>,
    from: Option<i64>,
    to: Option<i64>,
    limit: Option<u32>,
    offset: Option<u32>,
    state: State<'_, AppState>,
) -> Result<Vec<PriceHistoryRecord>, CommandError> {
    state
        .database
        .price_history_records(
            &item_id,
            &league_id,
            category_id.as_deref(),
            from,
            to,
            limit.unwrap_or(500),
            offset.unwrap_or(0),
        )
        .await
        .map_err(command_error)
}

#[tauri::command(rename_all = "camelCase")]
pub async fn get_currency_history(
    currency_id: String,
    league_id: String,
    category_id: Option<String>,
    from: Option<i64>,
    to: Option<i64>,
    limit: Option<u32>,
    offset: Option<u32>,
    state: State<'_, AppState>,
) -> Result<Vec<CurrencyHistoryRecord>, CommandError> {
    state
        .database
        .currency_history_records(
            &currency_id,
            &league_id,
            category_id.as_deref(),
            from,
            to,
            limit.unwrap_or(500),
            offset.unwrap_or(0),
        )
        .await
        .map_err(command_error)
}

#[tauri::command(rename_all = "camelCase")]
pub async fn search_valuation_items(
    league_id: String,
    category_id: String,
    query: String,
    limit: Option<u32>,
    state: State<'_, AppState>,
) -> Result<Vec<AnalyticsItemCandidate>, CommandError> {
    ConversionService::new(state.database.clone())
        .search_items(&league_id, &category_id, &query, limit.unwrap_or(50))
        .await
        .map_err(command_error)
}

#[tauri::command(rename_all = "camelCase")]
pub async fn get_supported_currencies(
    league_id: String,
    state: State<'_, AppState>,
) -> Result<Vec<CurrencyOption>, CommandError> {
    ConversionService::new(state.database.clone())
        .discover_currencies(&league_id)
        .await
        .map_err(command_error)
}

#[tauri::command(rename_all = "camelCase")]
pub async fn get_item_valuation(
    item_id: String,
    league_id: String,
    category_id: String,
    target_currency_id: Option<String>,
    state: State<'_, AppState>,
) -> Result<Option<ItemValuation>, CommandError> {
    ConversionService::new(state.database.clone())
        .current_valuation(
            &item_id,
            &league_id,
            &category_id,
            target_currency_id.as_deref(),
        )
        .await
        .map_err(command_error)
}

#[tauri::command(rename_all = "camelCase")]
pub async fn get_historical_valuations(
    item_id: String,
    league_id: String,
    category_id: String,
    target_currency_id: String,
    from: Option<i64>,
    to: Option<i64>,
    limit: Option<u32>,
    offset: Option<u32>,
    state: State<'_, AppState>,
) -> Result<Vec<HistoricalValuation>, CommandError> {
    ConversionService::new(state.database.clone())
        .historical_valuations(
            &item_id,
            &league_id,
            &category_id,
            &target_currency_id,
            from,
            to,
            limit.unwrap_or(100),
            offset.unwrap_or(0),
        )
        .await
        .map_err(command_error)
}

#[tauri::command]
pub async fn list_mcp_clients(
    state: State<'_, AppState>,
) -> Result<Vec<crate::permissions::McpClient>, CommandError> {
    state.permissions.clients().await.map_err(command_error)
}

#[tauri::command(rename_all = "camelCase")]
pub async fn register_mcp_client(
    display_name: String,
    client_type: String,
    state: State<'_, AppState>,
) -> Result<crate::permissions::McpClient, CommandError> {
    state
        .permissions
        .register_client(&display_name, &client_type)
        .await
        .map_err(command_error)
}

#[tauri::command(rename_all = "camelCase")]
pub async fn set_mcp_client_enabled(
    client_id: String,
    enabled: bool,
    state: State<'_, AppState>,
) -> Result<(), CommandError> {
    state
        .permissions
        .set_client_enabled(&client_id, enabled)
        .await
        .map_err(command_error)
}

#[tauri::command(rename_all = "camelCase")]
pub async fn set_mcp_client_permission(
    client_id: String,
    permission: String,
    allowed: bool,
    state: State<'_, AppState>,
) -> Result<(), CommandError> {
    state
        .permissions
        .set_permission(&client_id, &permission, allowed)
        .await
        .map_err(command_error)
}

#[tauri::command(rename_all = "camelCase")]
pub async fn set_mcp_source_grant(
    client_id: String,
    allowed: bool,
    state: State<'_, AppState>,
) -> Result<(), CommandError> {
    state
        .permissions
        .set_source_grant(&client_id, allowed)
        .await
        .map_err(command_error)
}

#[tauri::command(rename_all = "camelCase")]
pub async fn set_ai_network_mode(
    mode: String,
    state: State<'_, AppState>,
) -> Result<(), CommandError> {
    state
        .permissions
        .set_network_mode(&mode)
        .await
        .map_err(command_error)
}

#[tauri::command(rename_all = "camelCase")]
pub async fn issue_mcp_credential(
    client_id: String,
    expires_in_days: Option<u32>,
    state: State<'_, AppState>,
) -> Result<String, CommandError> {
    state
        .permissions
        .issue_credential(&client_id, false, expires_in_days)
        .await
        .map_err(command_error)
}

#[tauri::command(rename_all = "camelCase")]
pub async fn rotate_mcp_credential(
    client_id: String,
    expires_in_days: Option<u32>,
    state: State<'_, AppState>,
) -> Result<String, CommandError> {
    state
        .permissions
        .issue_credential(&client_id, true, expires_in_days)
        .await
        .map_err(command_error)
}

#[tauri::command(rename_all = "camelCase")]
pub async fn revoke_mcp_credentials(
    client_id: String,
    state: State<'_, AppState>,
) -> Result<(), CommandError> {
    state
        .permissions
        .revoke_credentials(&client_id)
        .await
        .map_err(command_error)
}

#[tauri::command]
pub async fn get_network_approvals(
    state: State<'_, AppState>,
) -> Result<Vec<crate::permissions::Approval>, CommandError> {
    state
        .permissions
        .approvals(200)
        .await
        .map_err(command_error)
}

#[tauri::command(rename_all = "camelCase")]
pub async fn decide_network_approval(
    approval_id: String,
    decision: String,
    state: State<'_, AppState>,
) -> Result<(), CommandError> {
    state
        .permissions
        .decide_approval(&approval_id, &decision)
        .await
        .map_err(command_error)
}

#[tauri::command]
pub async fn get_network_audit(
    state: State<'_, AppState>,
) -> Result<Vec<crate::permissions::AuditEvent>, CommandError> {
    state.permissions.audit(200).await.map_err(command_error)
}

#[tauri::command]
pub async fn get_retention_preview(
    state: State<'_, AppState>,
) -> Result<RetentionPreview, CommandError> {
    AnalyticsService::new(state.database.clone())
        .retention_preview()
        .await
        .map_err(command_error)
}

#[tauri::command]
pub async fn execute_historical_cleanup(
    confirmed: bool,
    state: State<'_, AppState>,
) -> Result<RetentionResult, CommandError> {
    state
        .database
        .cleanup_historical_snapshots(confirmed)
        .await
        .map_err(command_error)
}

#[tauri::command(rename_all = "camelCase")]
pub async fn get_dashboard_summary(
    league_id: String,
    state: State<'_, AppState>,
) -> Result<DashboardSummary, CommandError> {
    DashboardService::new(state.database.clone())
        .summary(&league_id)
        .await
        .map_err(command_error)
}

#[tauri::command(rename_all = "camelCase")]
pub async fn get_dashboard_activity(
    league_id: String,
    days: Option<u32>,
    state: State<'_, AppState>,
) -> Result<Vec<DashboardActivity>, CommandError> {
    DashboardService::new(state.database.clone())
        .activity(&league_id, days.unwrap_or(7))
        .await
        .map_err(command_error)
}

#[tauri::command(rename_all = "camelCase")]
pub async fn get_market_movers(
    league_id: String,
    window_days: Option<u32>,
    state: State<'_, AppState>,
) -> Result<DashboardMovers, CommandError> {
    DashboardService::new(state.database.clone())
        .movers(&league_id, window_days.unwrap_or(7))
        .await
        .map_err(command_error)
}

#[tauri::command(rename_all = "camelCase")]
pub async fn get_dashboard_currency_summary(
    league_id: String,
    state: State<'_, AppState>,
) -> Result<Vec<DashboardCurrency>, CommandError> {
    DashboardService::new(state.database.clone())
        .currency_summary(&league_id)
        .await
        .map_err(command_error)
}

#[tauri::command(rename_all = "camelCase")]
pub async fn search_market_explorer(
    filters: MarketExplorerFilters,
    state: State<'_, AppState>,
) -> Result<MarketExplorerPage, CommandError> {
    MarketExplorerService::new(state.database.clone())
        .search(filters)
        .await
        .map_err(command_error)
}

#[tauri::command(rename_all = "camelCase")]
pub async fn get_market_item_detail(
    item_id: String,
    league_id: String,
    category_id: String,
    target_currency_id: Option<String>,
    state: State<'_, AppState>,
) -> Result<Option<MarketItemDetail>, CommandError> {
    MarketExplorerService::new(state.database.clone())
        .detail(
            &item_id,
            &league_id,
            &category_id,
            target_currency_id.as_deref(),
        )
        .await
        .map_err(command_error)
}

#[tauri::command(rename_all = "camelCase")]
pub async fn get_market_item_attributes(
    item_id: String,
    league_id: String,
    category_id: String,
    state: State<'_, AppState>,
) -> Result<Option<MarketItemAttributes>, CommandError> {
    MarketExplorerService::new(state.database.clone())
        .attributes(&item_id, &league_id, &category_id)
        .await
        .map_err(command_error)
}
