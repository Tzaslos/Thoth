use std::{
    io,
    path::{Path, PathBuf},
};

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

pub fn resolve_database_path(default_path: PathBuf) -> PathBuf {
    std::env::var_os("THOTH_DATABASE_PATH")
        .map(PathBuf::from)
        .unwrap_or(default_path)
}

pub fn independent_database_path() -> io::Result<PathBuf> {
    if let Some(path) = std::env::var_os("THOTH_DATABASE_PATH") {
        return Ok(PathBuf::from(path));
    }
    if let Some(app_data) = std::env::var_os("APPDATA") {
        return Ok(PathBuf::from(app_data)
            .join("com.thoth.market-intelligence")
            .join("thoth.sqlite3"));
    }
    if let Some(home) = std::env::var_os("HOME") {
        return Ok(
            PathBuf::from(home).join(".local/share/com.thoth.market-intelligence/thoth.sqlite3")
        );
    }
    Err(io::Error::new(
        io::ErrorKind::NotFound,
        "set THOTH_DATABASE_PATH or APPDATA to locate the THOTH database",
    ))
}
