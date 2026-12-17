mod app;
mod commands;
mod config;
mod db;
mod error;

#[cfg(test)]
mod db_tests;

use std::sync::Arc;
use tauri::Manager;
use tracing_subscriber::EnvFilter;

pub fn run() {
    tauri::Builder::default()
        .setup(|app| {
            let data_dir = app.path().app_data_dir()?;
            let default_database_path = data_dir.join("thoth.sqlite3");
            let database_path = std::env::var_os("THOTH_DATABASE_PATH")
                .map(std::path::PathBuf::from)
                .unwrap_or(default_database_path);
            let database_dir = database_path
                .parent()
                .ok_or("database path must have a parent directory")?;
            std::fs::create_dir_all(database_dir)?;
            let database = tauri::async_runtime::block_on(db::Database::connect(&database_path))?;
            let settings = tauri::async_runtime::block_on(database.settings())?;
            let log_level = setting_value(&settings, "log_level", "info");
            let deployment_mode = setting_value(&settings, "deployment_mode", "standalone");
            init_logging(&log_level);
            let config = config::AppConfig::new(database_path.clone(), log_level, deployment_mode);

            app.manage(app::AppState {
                config: Arc::new(config),
                database,
            });

            tracing::info!(database = %database_path.display(), "THOTH initialized");
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::get_app_info,
            commands::get_settings,
            commands::update_setting
        ])
        .run(tauri::generate_context!())
        .expect("THOTH desktop runtime failed");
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
