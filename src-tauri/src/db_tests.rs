use std::time::{SystemTime, UNIX_EPOCH};

use super::db::Database;

fn temporary_database_path(label: &str) -> std::path::PathBuf {
    let unique = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("system clock must be after Unix epoch")
        .as_nanos();
    std::env::temp_dir().join(format!(
        "thoth-{label}-{}-{unique}.sqlite3",
        std::process::id()
    ))
}

#[tokio::test]
async fn fresh_database_initializes_and_repeated_initialization_is_safe() {
    let path = temporary_database_path("fresh");
    let database = Database::connect(&path).await.expect("initialize database");
    assert_eq!(database.applied_migrations().await.unwrap(), 1);
    let defaults = database.settings().await.unwrap();
    assert!(defaults.contains(&("deployment_mode".into(), "standalone".into())));
    assert!(defaults.contains(&("log_level".into(), "info".into())));
    drop(database);

    let reopened = Database::connect(&path).await.expect("reopen database");
    assert_eq!(reopened.applied_migrations().await.unwrap(), 1);
    assert_eq!(reopened.settings().await.unwrap().len(), 2);
    drop(reopened);
    let _ = std::fs::remove_file(&path);
    let _ = std::fs::remove_file(path.with_extension("sqlite3-wal"));
    let _ = std::fs::remove_file(path.with_extension("sqlite3-shm"));
}

#[tokio::test]
async fn settings_survive_database_reopen() {
    let path = temporary_database_path("persist");
    let database = Database::connect(&path).await.expect("initialize database");
    database
        .set_setting("theme", "dark")
        .await
        .expect("write setting");
    drop(database);

    let reopened = Database::connect(&path).await.expect("reopen database");
    assert!(reopened
        .settings()
        .await
        .unwrap()
        .contains(&("theme".into(), "dark".into())));
    drop(reopened);
    let _ = std::fs::remove_file(path);
}

#[tokio::test]
async fn database_path_errors_are_controlled() {
    let directory = std::env::temp_dir().join(format!("thoth-db-dir-{}", std::process::id()));
    std::fs::create_dir_all(&directory).expect("create directory");
    let result = Database::connect(&directory).await;
    assert!(result.is_err());
    let _ = std::fs::remove_dir_all(directory);
}
