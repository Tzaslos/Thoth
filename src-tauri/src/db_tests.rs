use std::{
    borrow::Cow,
    time::{SystemTime, UNIX_EPOCH},
};

use super::db::{Database, MIGRATOR};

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
    assert_eq!(database.applied_migrations().await.unwrap(), 2);
    let defaults = database.settings().await.unwrap();
    assert!(defaults.contains(&("deployment_mode".into(), "standalone".into())));
    assert!(defaults.contains(&("log_level".into(), "info".into())));
    assert!(defaults.contains(&("collection_interval_minutes".into(), "60".into())));
    assert_eq!(database.market_categories(false).await.unwrap().len(), 24);
    drop(database);

    let reopened = Database::connect(&path).await.expect("reopen database");
    assert_eq!(reopened.applied_migrations().await.unwrap(), 2);
    assert_eq!(reopened.settings().await.unwrap().len(), 10);
    drop(reopened);
    let _ = std::fs::remove_file(&path);
    let _ = std::fs::remove_file(path.with_extension("sqlite3-wal"));
    let _ = std::fs::remove_file(path.with_extension("sqlite3-shm"));
}

#[tokio::test]
async fn phase_one_database_migrates_without_losing_existing_settings() {
    let path = temporary_database_path("phase-one");
    let options = sqlx::sqlite::SqliteConnectOptions::new()
        .filename(&path)
        .create_if_missing(true);
    let pool = sqlx::SqlitePool::connect_with(options).await.unwrap();
    let phase_one = sqlx::migrate::Migrator {
        migrations: Cow::Owned(vec![MIGRATOR
            .iter()
            .find(|migration| migration.version == 1)
            .unwrap()
            .clone()]),
        ignore_missing: false,
        locking: true,
        no_tx: false,
    };
    phase_one.run(&pool).await.unwrap();
    sqlx::query("INSERT INTO app_settings (key, value) VALUES ('user_note', 'keep me')")
        .execute(&pool)
        .await
        .unwrap();
    pool.close().await;

    let database = Database::connect(&path)
        .await
        .expect("apply Phase 02 migration");
    assert_eq!(database.applied_migrations().await.unwrap(), 2);
    assert!(database
        .settings()
        .await
        .unwrap()
        .contains(&("user_note".into(), "keep me".into())));
    assert_eq!(database.market_categories(false).await.unwrap().len(), 24);
    drop(database);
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
