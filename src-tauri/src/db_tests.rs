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
    assert_eq!(database.applied_migrations().await.unwrap(), 10);
    let defaults = database.settings().await.unwrap();
    assert!(defaults.contains(&("deployment_mode".into(), "standalone".into())));
    assert!(defaults.contains(&("log_level".into(), "info".into())));
    assert!(defaults.contains(&("collection_interval_minutes".into(), "60".into())));
    assert!(defaults.contains(&("history_retention_unit".into(), "unlimited".into())));
    assert!(defaults.contains(&("ai_network_mode".into(), "disabled".into())));
    assert_eq!(database.market_categories(false).await.unwrap().len(), 24);
    drop(database);

    let reopened = Database::connect(&path).await.expect("reopen database");
    assert_eq!(reopened.applied_migrations().await.unwrap(), 10);
    let reopened_settings = reopened.settings().await.unwrap();
    assert_eq!(reopened_settings.len(), 40);
    assert!(reopened_settings.contains(&("assistant_ai_connection_mode".into(), "local".into())));
    assert!(reopened_settings.contains(&(
        "assistant_lemonade_endpoint".into(),
        "http://127.0.0.1:13305".into()
    )));
    drop(reopened);
    let _ = std::fs::remove_file(&path);
    let _ = std::fs::remove_file(path.with_extension("sqlite3-wal"));
    let _ = std::fs::remove_file(path.with_extension("sqlite3-shm"));
}

#[tokio::test]
async fn release_upgrade_fixtures_from_phases_six_eight_ten_and_eleven_preserve_data() {
    for (phase, version) in [
        ("phase-six", 6_i64),
        ("phase-eight", 8),
        ("phase-ten", 10),
        ("phase-eleven", 10),
    ] {
        let path = temporary_database_path(phase);
        let options = sqlx::sqlite::SqliteConnectOptions::new()
            .filename(&path)
            .create_if_missing(true)
            .foreign_keys(true);
        let pool = sqlx::SqlitePool::connect_with(options).await.unwrap();
        let fixture = sqlx::migrate::Migrator {
            migrations: Cow::Owned(
                MIGRATOR
                    .iter()
                    .filter(|migration| migration.version <= version)
                    .cloned()
                    .collect(),
            ),
            ignore_missing: false,
            locking: true,
            no_tx: false,
        };
        fixture.run(&pool).await.unwrap();
        sqlx::query("INSERT INTO app_settings(key,value) VALUES('release_fixture_note',?)")
            .bind(phase)
            .execute(&pool)
            .await
            .unwrap();
        if version >= 6 {
            sqlx::query("INSERT INTO watchlists(watchlist_id,name,notes) VALUES('release-fixture','Saved watchlist','keep this watchlist')")
                .execute(&pool)
                .await
                .unwrap();
        }
        if version >= 8 {
            sqlx::query("INSERT INTO assistant_conversations(conversation_id,title,model_id) VALUES('release-fixture','Saved conversation','qwen-local')")
                .execute(&pool)
                .await
                .unwrap();
        }
        if version >= 10 {
            sqlx::query("INSERT INTO app_settings(key,value) VALUES('assistant_remote_ai_endpoint','https://host.example.ts.net'),('appearance_mode','system'),('appearance_sidebar','collapsed') ON CONFLICT(key) DO UPDATE SET value=excluded.value")
                .execute(&pool)
                .await
                .unwrap();
        }
        pool.close().await;

        let upgraded = Database::connect(&path)
            .await
            .expect("apply release migrations to historical database fixture");
        let versions: Vec<i64> = sqlx::query_scalar(
            "SELECT version FROM _sqlx_migrations WHERE success=1 ORDER BY version",
        )
        .fetch_all(&upgraded.pool)
        .await
        .unwrap();
        assert_eq!(versions, (1_i64..=10).collect::<Vec<_>>(), "{phase}");
        assert!(upgraded
            .settings()
            .await
            .unwrap()
            .contains(&("release_fixture_note".into(), phase.into())));
        if version >= 6 {
            let name: String = sqlx::query_scalar(
                "SELECT name FROM watchlists WHERE watchlist_id='release-fixture'",
            )
            .fetch_one(&upgraded.pool)
            .await
            .unwrap();
            assert_eq!(name, "Saved watchlist", "{phase}");
        }
        if version >= 8 {
            let title: String = sqlx::query_scalar(
                "SELECT title FROM assistant_conversations WHERE conversation_id='release-fixture'",
            )
            .fetch_one(&upgraded.pool)
            .await
            .unwrap();
            assert_eq!(title, "Saved conversation", "{phase}");
        }
        if version >= 10 {
            let settings = upgraded.settings().await.unwrap();
            assert!(settings.contains(&(
                "assistant_remote_ai_endpoint".into(),
                "https://host.example.ts.net".into()
            )));
            assert!(settings.contains(&("appearance_mode".into(), "system".into())));
            assert!(settings.contains(&("appearance_sidebar".into(), "collapsed".into())));
        }
        drop(upgraded);
        let _ = std::fs::remove_file(&path);
        let _ = std::fs::remove_file(path.with_extension("sqlite3-wal"));
        let _ = std::fs::remove_file(path.with_extension("sqlite3-shm"));
    }
}

#[tokio::test]
async fn assistant_model_tasks_migration_preserves_choices_and_copies_tool_test() {
    let path = temporary_database_path("assistant-model-tasks");
    let options = sqlx::sqlite::SqliteConnectOptions::new()
        .filename(&path)
        .create_if_missing(true)
        .foreign_keys(true);
    let pool = sqlx::SqlitePool::connect_with(options).await.unwrap();
    let phase_seven = sqlx::migrate::Migrator {
        migrations: Cow::Owned(
            MIGRATOR
                .iter()
                .filter(|migration| migration.version <= 7)
                .cloned()
                .collect(),
        ),
        ignore_missing: false,
        locking: true,
        no_tx: false,
    };
    phase_seven.run(&pool).await.unwrap();
    sqlx::query("UPDATE app_settings SET value='my-chat-model' WHERE key='assistant_model_id'")
        .execute(&pool)
        .await
        .unwrap();
    sqlx::query(
        "UPDATE app_settings SET value='my-transcriber' WHERE key='assistant_whisper_model_id'",
    )
    .execute(&pool)
    .await
    .unwrap();
    sqlx::query("INSERT INTO assistant_model_capabilities(model_id,tool_calling_supported,failure_reason) VALUES('my-chat-model',1,NULL)").execute(&pool).await.unwrap();
    pool.close().await;

    let database = Database::connect(&path)
        .await
        .expect("apply model-task migration");
    let settings = database.settings().await.unwrap();
    assert!(settings.contains(&("assistant_model_id".into(), "my-chat-model".into())));
    assert!(settings.contains(&("assistant_whisper_model_id".into(), "my-transcriber".into())));
    assert!(settings.contains(&("assistant_kokoro_model_id".into(), "kokoro-v1".into())));
    let task_status: String = sqlx::query_scalar("SELECT test_status FROM assistant_model_task_capabilities WHERE model_id='my-chat-model' AND task_type='tool_calling'").fetch_one(&database.pool).await.unwrap();
    assert_eq!(task_status, "passed");
    drop(database);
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
    assert_eq!(database.applied_migrations().await.unwrap(), 10);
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
async fn phase_two_database_upgrade_preserves_current_values_and_repairs_cached_timestamp() {
    let path = temporary_database_path("phase-two");
    let options = sqlx::sqlite::SqliteConnectOptions::new()
        .filename(&path)
        .create_if_missing(true)
        .foreign_keys(true);
    let pool = sqlx::SqlitePool::connect_with(options).await.unwrap();
    let phase_two = sqlx::migrate::Migrator {
        migrations: Cow::Owned(
            MIGRATOR
                .iter()
                .filter(|migration| migration.version <= 2)
                .cloned()
                .collect(),
        ),
        ignore_missing: false,
        locking: true,
        no_tx: false,
    };
    phase_two.run(&pool).await.unwrap();
    sqlx::query("INSERT INTO leagues (league_id, name) VALUES ('League One', 'League One')")
        .execute(&pool)
        .await
        .unwrap();
    sqlx::query("INSERT INTO collection_jobs (source_id, league_id, started_at, status) VALUES ('poe_ninja', 'League One', '2023-11-14T22:13:20Z', 'completed')")
        .execute(&pool)
        .await
        .unwrap();
    sqlx::query("INSERT INTO market_items (item_id, item_name, category_id) VALUES ('stash:UniqueWeapons:test', 'Test Sword', 'unique_weapons')")
        .execute(&pool)
        .await
        .unwrap();
    sqlx::query("INSERT INTO current_market_prices (item_id, league_id, source_id, category_id, primary_value, observed_at) VALUES ('stash:UniqueWeapons:test', 'League One', 'poe_ninja', 'unique_weapons', 12.5, '2023-11-14T22:13:30Z')")
        .execute(&pool)
        .await
        .unwrap();
    sqlx::query("INSERT INTO http_response_cache (cache_key, response_body, expires_at, fetched_at, last_checked_at) VALUES ('poe_ninja:stash:League One:UniqueWeapons', '{}', 1700000600, 1700000000, 1700000030)")
        .execute(&pool)
        .await
        .unwrap();
    sqlx::query("INSERT INTO app_settings (key, value) VALUES ('user_note', 'keep me')")
        .execute(&pool)
        .await
        .unwrap();
    MIGRATOR.run(&pool).await.unwrap();
    let preserved_value: f64 = sqlx::query_scalar("SELECT primary_value FROM current_market_prices WHERE item_id = 'stash:UniqueWeapons:test'")
        .fetch_one(&pool).await.unwrap();
    let corrected_time: String = sqlx::query_scalar(
        "SELECT observed_at FROM current_market_prices WHERE item_id = 'stash:UniqueWeapons:test'",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    let retained_setting: String =
        sqlx::query_scalar("SELECT value FROM app_settings WHERE key = 'user_note'")
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(preserved_value, 12.5);
    assert_eq!(corrected_time, "2023-11-14T22:13:20.000Z");
    assert_eq!(retained_setting, "keep me");
    assert_eq!(
        sqlx::query_scalar::<_, i64>("SELECT COUNT(*) FROM market_price_snapshots")
            .fetch_one(&pool)
            .await
            .unwrap(),
        0
    );
    assert_eq!(
        sqlx::query_scalar::<_, i64>(
            "SELECT COUNT(*) FROM app_settings WHERE key LIKE 'history_retention_%'"
        )
        .fetch_one(&pool)
        .await
        .unwrap(),
        2
    );
    pool.close().await;
    let _ = std::fs::remove_file(&path);
    let _ = std::fs::remove_file(path.with_extension("sqlite3-wal"));
    let _ = std::fs::remove_file(path.with_extension("sqlite3-shm"));
}

#[tokio::test]
async fn phase_three_upgrade_links_current_jobs_and_keeps_snapshots_immutable() {
    let path = temporary_database_path("phase-three");
    let options = sqlx::sqlite::SqliteConnectOptions::new()
        .filename(&path)
        .create_if_missing(true)
        .foreign_keys(true);
    let pool = sqlx::SqlitePool::connect_with(options).await.unwrap();
    let phase_three = sqlx::migrate::Migrator {
        migrations: Cow::Owned(
            MIGRATOR
                .iter()
                .filter(|migration| migration.version <= 3)
                .cloned()
                .collect(),
        ),
        ignore_missing: false,
        locking: true,
        no_tx: false,
    };
    phase_three.run(&pool).await.unwrap();
    sqlx::query("INSERT INTO leagues (league_id, name) VALUES ('League One', 'League One')")
        .execute(&pool)
        .await
        .unwrap();
    sqlx::query("INSERT INTO collection_jobs (source_id, league_id, started_at, status) VALUES ('poe_ninja', 'League One', '2023-11-14T22:13:20Z', 'completed')")
        .execute(&pool)
        .await
        .unwrap();
    let job_id: i64 = sqlx::query_scalar("SELECT job_id FROM collection_jobs LIMIT 1")
        .fetch_one(&pool)
        .await
        .unwrap();
    sqlx::query("INSERT INTO market_items (item_id, item_name, category_id) VALUES ('stash:UniqueWeapons:test', 'Test Sword', 'unique_weapons'), ('exchange:Currency:chaos', 'Chaos Orb', 'currency')")
        .execute(&pool)
        .await
        .unwrap();
    sqlx::query("INSERT INTO current_market_prices (item_id, league_id, source_id, category_id, primary_value, observed_at) VALUES ('stash:UniqueWeapons:test', 'League One', 'poe_ninja', 'unique_weapons', 10, '2023-11-14T22:13:20.000Z')")
        .execute(&pool)
        .await
        .unwrap();
    sqlx::query("INSERT INTO market_price_snapshots (item_id, league_id, source_id, category_id, primary_value, source_observed_at, collection_job_id) VALUES ('stash:UniqueWeapons:test', 'League One', 'poe_ninja', 'unique_weapons', 10, 1700000000, ?)")
        .bind(job_id)
        .execute(&pool)
        .await
        .unwrap();
    sqlx::query("INSERT INTO currency_rate_snapshots (currency_id, currency_name, item_id, league_id, source_id, category_id, reference_currency, exchange_rate, primary_value, source_observed_at, collection_job_id) VALUES ('chaos', 'Chaos Orb', 'exchange:Currency:chaos', 'League One', 'poe_ninja', 'currency', 'divine', 25.34, 0.03947, 1700000000, ?)")
        .bind(job_id)
        .execute(&pool)
        .await
        .unwrap();

    MIGRATOR.run(&pool).await.unwrap();
    let linked_job: Option<i64> = sqlx::query_scalar(
        "SELECT collection_job_id FROM current_market_prices WHERE item_id = 'stash:UniqueWeapons:test'",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    let snapshot_reference: Option<String> = sqlx::query_scalar(
        "SELECT reference_currency FROM market_price_snapshots WHERE item_id = 'stash:UniqueWeapons:test'",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(linked_job, Some(job_id));
    assert_eq!(snapshot_reference, None);
    assert!(sqlx::query("UPDATE market_price_snapshots SET primary_value = 20 WHERE item_id = 'stash:UniqueWeapons:test'")
        .execute(&pool)
        .await
        .is_err());
    pool.close().await;

    let database = Database::connect(&path).await.unwrap();
    assert_eq!(
        database
            .currency_reference_for_price("League One", "poe_ninja", Some(job_id), 1_700_000_000,)
            .await
            .unwrap()
            .map(|value| value.0),
        Some("divine".into())
    );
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
async fn retention_preview_requires_confirmation_and_only_removes_old_snapshots() {
    use crate::sources::{MarketObservation, MarketOverview, SourceFetchMetadata};
    let path = temporary_database_path("retention");
    let database = Database::connect(&path).await.unwrap();
    let league = crate::sources::League {
        id: "Retention League".into(),
        name: "Retention League".into(),
        active: true,
    };
    database
        .discover_leagues(std::slice::from_ref(&league))
        .await
        .unwrap();
    let category = database
        .market_categories(false)
        .await
        .unwrap()
        .into_iter()
        .find(|row| row.id == "unique_weapons")
        .unwrap();
    let job = database.start_job(Some(&league.id)).await.unwrap().unwrap();
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs() as i64;
    let item_id = "stash:UniqueWeapons:retention";
    let overview = MarketOverview {
        observations: vec![MarketObservation {
            item_id: item_id.into(),
            name: "Retention item".into(),
            base_type: None,
            category_id: category.id.clone(),
            details_id: None,
            primary_value: 7.0,
            reference_currency: None,
            listing_count: None,
            metadata_json: None,
        }],
        currency_rates: vec![],
        reference_currency: None,
        retrieved_at: now,
    };
    database
        .persist_overview(
            job,
            &league,
            &category,
            &overview,
            SourceFetchMetadata {
                http_status: 200,
                from_cache: false,
                not_modified: false,
                source_observed_at: now,
                last_checked_at: now,
            },
        )
        .await
        .unwrap();
    database
        .finish_job(job, "completed", 1, 1, None)
        .await
        .unwrap();
    database
        .set_setting("history_retention_unit", "days")
        .await
        .unwrap();
    database
        .set_setting("history_retention_amount", "1")
        .await
        .unwrap();
    assert!(database.cleanup_historical_snapshots(false).await.is_err());
    let preview = database.retention_preview().await.unwrap();
    assert_eq!(preview.price_snapshots_to_delete, 0);
    assert_eq!(
        database
            .cleanup_historical_snapshots(true)
            .await
            .unwrap()
            .total_deleted,
        0
    );
    assert_eq!(database.current_price_count().await.unwrap(), 1);
    assert_eq!(database.price_snapshot_count().await.unwrap(), 1);
    assert!(database
        .retention_preview()
        .await
        .unwrap()
        .last_cleanup_at
        .is_some());
    drop(database);
    let _ = std::fs::remove_file(&path);
    let _ = std::fs::remove_file(path.with_extension("sqlite3-wal"));
    let _ = std::fs::remove_file(path.with_extension("sqlite3-shm"));
}

#[tokio::test]
async fn database_path_errors_are_controlled() {
    let directory = std::env::temp_dir().join(format!("thoth-db-dir-{}", std::process::id()));
    std::fs::create_dir_all(&directory).expect("create directory");
    let result = Database::connect(&directory).await;
    assert!(result.is_err());
    let _ = std::fs::remove_dir_all(directory);
}
