use serde::Serialize;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum AppError {
    #[error("Database operation failed")]
    Database(#[from] sqlx::Error),
    #[error("Database migration failed: {0}")]
    Migration(#[from] sqlx::migrate::MigrateError),
    #[error("Market source request failed")]
    Source(#[from] crate::sources::SourceError),
    #[error("Collection failed: {0}")]
    Collection(String),
    #[error("Invalid setting: {0}")]
    InvalidSetting(String),
}

#[derive(Debug, Serialize)]
pub struct CommandError {
    pub code: &'static str,
    pub message: String,
}

impl From<AppError> for CommandError {
    fn from(error: AppError) -> Self {
        let code = match error {
            AppError::Database(_) | AppError::Migration(_) => "database_error",
            AppError::Source(_) => "source_error",
            AppError::Collection(_) => "collection_error",
            AppError::InvalidSetting(_) => "invalid_input",
        };
        tracing::error!(error = %error, "Backend command failed");
        Self {
            code,
            message: error.to_string(),
        }
    }
}
