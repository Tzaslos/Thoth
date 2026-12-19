mod analytics;
mod app;
mod assistant;
mod collection;
mod commands;
pub mod config;
mod conversion;
mod dashboard;
mod db;
mod error;
pub mod maintenance;
mod market_explorer;
mod mcp;
mod permissions;
pub mod remote_host;
mod sources;
mod voice;
mod watchlists;

pub use mcp::McpMode;

pub fn build_identity() -> String {
    format!(
        "THOTH {} ({}, commit {}, built {}, {})",
        env!("CARGO_PKG_VERSION"),
        env!("THOTH_RELEASE_DESIGNATION"),
        env!("THOTH_BUILD_COMMIT"),
        env!("THOTH_BUILD_DATE_UTC"),
        env!("THOTH_TARGET_ARCHITECTURE"),
    )
}

#[cfg(test)]
mod db_tests;

use std::sync::Arc;
use tauri::{Manager, RunEvent};
use tracing_subscriber::EnvFilter;

pub fn run() {
    let app = tauri::Builder::default()
        .setup(|app| {
            let data_dir = app.path().app_data_dir()?;
            let database_path = config::resolve_database_path(data_dir.join("thoth.sqlite3"));
            let database_dir = database_path
                .parent()
                .ok_or("database path must have a parent directory")?;
            std::fs::create_dir_all(database_dir)?;
            let database = tauri::async_runtime::block_on(db::Database::connect(&database_path))?;
            let settings = tauri::async_runtime::block_on(database.settings())?;
            let log_level = setting_value(&settings, "log_level", "info");
            let deployment_mode = setting_value(&settings, "deployment_mode", "standalone");
            init_logging(&log_level);
            let collection_settings =
                tauri::async_runtime::block_on(collection::CollectionSettings::load(&database))?;
            let config = config::AppConfig::new(database_path.clone(), log_level, deployment_mode);
            let source = Arc::new(
                sources::PoeNinjaSource::new(
                    database.clone(),
                    sources::PoeNinjaSourceConfig {
                        timeout: collection_settings.request_timeout,
                        retry_max_attempts: collection_settings.retry_max_attempts,
                        retry_base_delay: std::time::Duration::from_millis(500),
                        contact: collection_settings.contact.clone(),
                    },
                )
                .map_err(|error| std::io::Error::other(error.to_string()))?,
            );
            let collector = Arc::new(collection::CollectionService::new(database.clone(), source));
            // Keep the scheduler alive even when initially disabled so local setting changes
            // can enable collection without requiring an application restart.
            let scheduled = collector.clone();
            tauri::async_runtime::spawn(async move {
                if let Err(error) = scheduled.run_scheduler(false).await {
                    tracing::error!(error = %error, "Market collection scheduler stopped");
                }
            });

            let permissions = permissions::PermissionService::new(database.clone());
            let assistant = assistant::AssistantService::new(
                database.clone(),
                app.path().app_data_dir()?.join("assistant-audio"),
            )
            .map_err(|error| std::io::Error::other(error.to_string()))?;
            let voice = voice::VoiceService::new(database.clone());
            app.manage(app::AppState {
                config: Arc::new(config),
                database,
                collector,
                permissions,
                assistant,
                voice,
            });

            tracing::info!(database = %database_path.display(), "THOTH initialized");
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::get_app_info,
            commands::get_settings,
            commands::update_setting,
            commands::get_leagues,
            commands::get_market_categories,
            commands::set_market_category_enabled,
            commands::start_market_collection,
            commands::cancel_market_collection,
            commands::get_collection_status,
            commands::get_data_source_health,
            commands::get_analytics_items,
            commands::get_analytics_currencies,
            commands::get_analytics_counts,
            commands::get_item_analytics,
            commands::get_currency_analytics,
            commands::get_price_history,
            commands::get_currency_history,
            commands::get_retention_preview,
            commands::execute_historical_cleanup,
            commands::get_dashboard_summary,
            commands::get_dashboard_activity,
            commands::get_market_movers,
            commands::get_dashboard_currency_summary,
            commands::search_market_explorer,
            commands::get_market_item_detail,
            commands::get_market_item_attributes,
            commands::search_valuation_items,
            commands::get_supported_currencies,
            commands::get_item_valuation,
            commands::get_historical_valuations,
            commands::list_mcp_clients,
            commands::register_mcp_client,
            commands::set_mcp_client_enabled,
            commands::set_mcp_client_permission,
            commands::set_mcp_source_grant,
            commands::set_ai_network_mode,
            commands::issue_mcp_credential,
            commands::rotate_mcp_credential,
            commands::revoke_mcp_credentials,
            commands::get_network_approvals,
            commands::decide_network_approval,
            commands::get_network_audit,
            commands::list_watchlists,
            commands::get_watchlist_entries,
            commands::get_watchlist_portfolio_summary,
            commands::get_watchlist_historical_performance,
            commands::create_watchlist,
            commands::update_watchlist,
            commands::add_watchlist_item,
            commands::update_watchlist_entry,
            commands::transfer_watchlist_item,
            commands::get_watchlist_alert_events,
            commands::get_watchlist_alert_rules,
            commands::update_watchlist_alert_rule,
            commands::acknowledge_watchlist_alerts,
            commands::create_watchlist_alert_rule,
            commands::compare_market_items,
            commands::assistant_get_settings,
            commands::assistant_update_setting,
            commands::assistant_store_secret,
            commands::assistant_remove_secret,
            commands::assistant_get_models,
            commands::assistant_get_model_details,
            commands::assistant_refresh_models,
            commands::assistant_get_model_task_capability,
            commands::assistant_test_transcription,
            commands::assistant_test_tts,
            commands::assistant_test_connection,
            commands::assistant_test_tool_calling,
            commands::assistant_get_tool_calling_capability,
            commands::assistant_list_conversations,
            commands::assistant_new_conversation,
            commands::assistant_get_messages,
            commands::assistant_rename_conversation,
            commands::assistant_delete_conversation,
            commands::assistant_clear_history,
            commands::assistant_send_message,
            commands::assistant_cancel,
            commands::assistant_transcribe_wav,
            commands::assistant_speak,
            commands::assistant_stop_speech
        ])
        .build(tauri::generate_context!())
        .expect("THOTH desktop runtime failed to initialize");
    app.run(|handle, event| {
        if matches!(event, RunEvent::Exit) {
            handle.state::<app::AppState>().collector.cancel_all();
        }
    });
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ServiceMode {
    Scheduled,
    Once,
    LiveCheck,
}

pub async fn backup_default_database(
    directory: &std::path::Path,
) -> Result<maintenance::BackupReceipt, Box<dyn std::error::Error>> {
    maintenance::backup_default_database(directory).await
}

pub async fn verify_database_backup(
    path: &std::path::Path,
) -> Result<String, Box<dyn std::error::Error>> {
    maintenance::verify_backup(path).await
}

pub async fn restore_default_database(
    backup: &std::path::Path,
    directory: &std::path::Path,
    confirmed: bool,
) -> Result<maintenance::BackupReceipt, Box<dyn std::error::Error>> {
    maintenance::restore_default_database(backup, directory, confirmed).await
}

pub async fn run_mcp(mode: McpMode) -> Result<(), Box<dyn std::error::Error>> {
    let database_path = config::independent_database_path()?;
    let parent = database_path
        .parent()
        .ok_or("database path must have a parent directory")?;
    std::fs::create_dir_all(parent)?;
    let database = db::Database::connect(&database_path).await?;
    let log_level = database
        .setting("log_level")
        .await?
        .unwrap_or_else(|| "info".into());
    init_stderr_logging(&log_level);
    let settings = collection::CollectionSettings::load(&database).await?;
    let source = Arc::new(sources::PoeNinjaSource::new(
        database.clone(),
        sources::PoeNinjaSourceConfig {
            timeout: settings.request_timeout,
            retry_max_attempts: settings.retry_max_attempts,
            retry_base_delay: std::time::Duration::from_millis(500),
            contact: settings.contact,
        },
    )?);
    let collector = Arc::new(collection::CollectionService::new(database.clone(), source));
    mcp::serve(database, collector, mode).await
}

pub async fn run_service(mode: ServiceMode) -> Result<(), Box<dyn std::error::Error>> {
    let database_path = config::independent_database_path()?;
    let parent = database_path
        .parent()
        .ok_or("database path must have a parent directory")?;
    std::fs::create_dir_all(parent)?;
    let database = db::Database::connect(&database_path).await?;
    let settings = collection::CollectionSettings::load(&database).await?;
    let log_level = database
        .setting("log_level")
        .await?
        .unwrap_or_else(|| "info".into());
    init_logging(&log_level);
    let source = Arc::new(sources::PoeNinjaSource::new(
        database.clone(),
        sources::PoeNinjaSourceConfig {
            timeout: settings.request_timeout,
            retry_max_attempts: settings.retry_max_attempts,
            retry_base_delay: std::time::Duration::from_millis(500),
            contact: settings.contact,
        },
    )?);
    let collector = collection::CollectionService::new(database, source.clone());

    match mode {
        ServiceMode::Once => collector.run_scheduler(true).await?,
        ServiceMode::LiveCheck => {
            let cancellation = tokio_util::sync::CancellationToken::new();
            let report = source.live_check(&cancellation).await?;
            println!("{}", serde_json::to_string_pretty(&report)?);
        }
        ServiceMode::Scheduled => {
            tokio::select! {
                result = collector.run_scheduler(false) => result?,
                signal = tokio::signal::ctrl_c() => {
                    signal?;
                    collector.cancel_all();
                }
            }
        }
    }
    Ok(())
}

fn setting_value(settings: &[(String, String)], key: &str, default: &str) -> String {
    settings
        .iter()
        .find_map(|(setting, value)| (setting == key).then(|| value.clone()))
        .unwrap_or_else(|| default.to_owned())
}

fn init_logging(level: &str) {
    let configured = EnvFilter::try_new(level).unwrap_or_else(|_| EnvFilter::new("info"));
    let filter = EnvFilter::try_from_default_env().unwrap_or(configured);
    let _ = tracing_subscriber::fmt()
        .with_env_filter(filter)
        .with_target(false)
        .try_init();
}

fn init_stderr_logging(level: &str) {
    let configured = EnvFilter::try_new(level).unwrap_or_else(|_| EnvFilter::new("info"));
    let filter = EnvFilter::try_from_default_env().unwrap_or(configured);
    let _ = tracing_subscriber::fmt()
        .with_env_filter(filter)
        .with_target(false)
        .with_writer(std::io::stderr)
        .try_init();
}
