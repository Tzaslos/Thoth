use std::sync::Arc;

use crate::{
    collection::CollectionService, config::AppConfig, db::Database, permissions::PermissionService,
};

pub struct AppState {
    pub config: Arc<AppConfig>,
    pub database: Database,
    pub collector: Arc<CollectionService>,
    pub permissions: PermissionService,
}
