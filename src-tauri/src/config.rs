use std::path::{Path, PathBuf};

#[derive(Debug, Clone)]
pub struct AppConfig {
    database_path: PathBuf,
    log_level: String,
    deployment_mode: String,
}

impl AppConfig {
    pub fn new(database_path: PathBuf, log_level: String, deployment_mode: String) -> Self {
        Self {
            database_path,
            log_level,
            deployment_mode,
        }
    }

    pub fn database_path(&self) -> &Path {
        &self.database_path
    }

    pub fn log_level(&self) -> &str {
        &self.log_level
    }

    pub fn deployment_mode(&self) -> &str {
        &self.deployment_mode
    }
}
