use std::sync::Arc;

use crate::{config::AppConfig, db::Database};

pub struct AppState {
    pub config: Arc<AppConfig>,
    pub database: Database,
}
