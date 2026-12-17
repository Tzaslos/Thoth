use std::time::{SystemTime, UNIX_EPOCH};

use super::DashboardService;
use crate::db::Database;

fn test_path() -> std::path::PathBuf {
    let id = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    std::env::temp_dir().join(format!(
        "thoth-dashboard-{}-{id}.sqlite3",
        std::process::id()
    ))
}

async fn clean(path: &std::path::Path) {
    let _ = std::fs::remove_file(path);
    let _ = std::fs::remove_file(path.with_extension("sqlite3-wal"));
    let _ = std::fs::remove_file(path.with_extension("sqlite3-shm"));
}

async fn seed_league(database: &Database) {
    sqlx::query(
        "INSERT INTO leagues(league_id,name) VALUES('Dashboard League','Dashboard League')",
    )
    .execute(&database.pool)
    .await
    .unwrap();
}

async fn seed_item(
    database: &Database,
    item_id: &str,
    name: &str,
    current_reference: &str,
    baseline: Option<(i64, f64, &str)>,
    current: f64,
) {
    sqlx::query("INSERT INTO market_items(item_id,item_name,base_type,category_id) VALUES(?,?,?,'unique_weapons')")
        .bind(item_id).bind(name).bind("Test Base").execute(&database.pool).await.unwrap();
    sqlx::query("INSERT INTO current_market_prices(item_id,league_id,source_id,category_id,primary_value,reference_currency,listing_count,observed_at) VALUES(?,'Dashboard League','poe_ninja','unique_weapons',?,?,3,strftime('%Y-%m-%dT%H:%M:%SZ','now'))")
        .bind(item_id).bind(current).bind(current_reference).execute(&database.pool).await.unwrap();
    if let Some((observed_at, value, baseline_reference)) = baseline {
        sqlx::query("INSERT INTO collection_jobs(source_id,league_id,started_at,status) VALUES('poe_ninja','Dashboard League',strftime('%Y-%m-%dT%H:%M:%SZ','now'),'completed')")
            .execute(&database.pool).await.unwrap();
        let job_id: i64 = sqlx::query_scalar("SELECT last_insert_rowid()")
            .fetch_one(&database.pool)
            .await
            .unwrap();
        sqlx::query("INSERT INTO market_price_snapshots(item_id,league_id,source_id,category_id,primary_value,reference_currency,listing_count,source_observed_at,collection_job_id) VALUES(?,'Dashboard League','poe_ninja','unique_weapons',?,?,2,?,?)")
            .bind(item_id).bind(value).bind(baseline_reference).bind(observed_at).bind(job_id)
            .execute(&database.pool).await.unwrap();
    }
}

#[tokio::test]
async fn dashboard_reports_empty_and_populated_league_counts_and_freshness() {
    let path = test_path();
    let database = Database::connect(&path).await.unwrap();
    seed_league(&database).await;
    let service = DashboardService::new(database.clone());
    let empty = service.summary("Dashboard League").await.unwrap();
    assert_eq!(empty.item_count, 0);
    assert_eq!(empty.valid_currency_rate_count, 0);
    assert_eq!(
        empty.freshness,
        crate::analytics::AnalyticsStatus::UnavailableSourceData
    );
    assert_eq!(
        service.activity("Dashboard League", 7).await.unwrap().len(),
        7
    );

    seed_item(
        &database,
        "stash:unique_weapons:one",
        "Rising Sword",
        "divine",
        Some((now_seconds() - 7 * 86_400 - 10, 100.0, "divine")),
        125.0,
    )
    .await;
    seed_item(
        &database,
        "stash:unique_weapons:other-ref",
        "Wrong Reference",
        "divine",
        Some((now_seconds() - 7 * 86_400 - 10, 100.0, "chaos")),
        125.0,
    )
    .await;
    sqlx::query("INSERT INTO collection_jobs(source_id,league_id,started_at,status) VALUES('poe_ninja','Dashboard League',strftime('%Y-%m-%dT%H:%M:%SZ','now'),'completed')")
        .execute(&database.pool).await.unwrap();
    let recent_job: i64 = sqlx::query_scalar("SELECT last_insert_rowid()")
        .fetch_one(&database.pool)
        .await
        .unwrap();
    for (item_id, value, reference) in [
        ("stash:unique_weapons:one", 125.0, "divine"),
        ("stash:unique_weapons:other-ref", 125.0, "divine"),
    ] {
        sqlx::query("INSERT INTO market_price_snapshots(item_id,league_id,source_id,category_id,primary_value,reference_currency,listing_count,source_observed_at,collection_job_id) VALUES(?,'Dashboard League','poe_ninja','unique_weapons',?,?,3,?,?)")
            .bind(item_id).bind(value).bind(reference).bind(now_seconds()).bind(recent_job)
            .execute(&database.pool).await.unwrap();
    }
    sqlx::query(
        "INSERT INTO market_items(item_id,item_name,category_id) VALUES
        ('exchange:currency:valid','Valid Orb','currency'),
        ('exchange:fragments:valid','Valid Fragment Orb','fragments'),
        ('exchange:abyss:zero','Zero Rate Orb','abyss'),
        ('exchange:essences:missing','Missing Rate Orb','essences'),
        ('exchange:runes:infinite','Infinite Rate Orb','runes'),
        ('exchange:idols:negative','Negative Rate Orb','idols')",
    )
    .execute(&database.pool)
    .await
    .unwrap();
    for (item_id, category, currency_id, currency_name, rate, observed_at) in [
        (
            "exchange:currency:valid",
            "currency",
            "valid",
            "Valid Orb",
            Some(1.5),
            "strftime('%Y-%m-%dT%H:%M:%SZ','now')",
        ),
        (
            "exchange:fragments:valid",
            "fragments",
            "valid-fragment",
            "Valid Fragment Orb",
            Some(0.5),
            "strftime('%Y-%m-%dT%H:%M:%SZ','now')",
        ),
        (
            "exchange:abyss:zero",
            "abyss",
            "zero",
            "Zero Rate Orb",
            Some(0.0),
            "'2999-01-01T00:00:00Z'",
        ),
        (
            "exchange:essences:missing",
            "essences",
            "missing",
            "Missing Rate Orb",
            None,
            "'2999-01-02T00:00:00Z'",
        ),
        (
            "exchange:runes:infinite",
            "runes",
            "infinite",
            "Infinite Rate Orb",
            Some(f64::INFINITY),
            "'2999-01-03T00:00:00Z'",
        ),
    ] {
        let query = format!("INSERT INTO currency_rates(item_id,league_id,source_id,category_id,currency_id,currency_name,reference_currency,exchange_rate,primary_value,observed_at) VALUES(?,'Dashboard League','poe_ninja',?,?,?, 'divine',?,1,{observed_at})");
        sqlx::query(&query)
            .bind(item_id)
            .bind(category)
            .bind(currency_id)
            .bind(currency_name)
            .bind(rate)
            .execute(&database.pool)
            .await
            .unwrap();
    }
    let negative_rate = sqlx::query("INSERT INTO currency_rates(item_id,league_id,source_id,category_id,currency_id,currency_name,reference_currency,exchange_rate,primary_value,observed_at) VALUES('exchange:idols:negative','Dashboard League','poe_ninja','idols','negative','Negative Rate Orb','divine',-1,1,'2999-01-04T00:00:00Z')")
        .execute(&database.pool).await;
    assert!(
        negative_rate.is_err(),
        "the schema must reject negative rates"
    );
    let expected_latest_valid_rate_at: i64 = sqlx::query_scalar("SELECT MAX(CAST(strftime('%s',observed_at) AS INTEGER)) FROM currency_rates WHERE currency_id IN ('valid','valid-fragment')")
        .fetch_one(&database.pool).await.unwrap();

    let summary = service.summary("Dashboard League").await.unwrap();
    assert_eq!(summary.item_count, 2);
    assert_eq!(summary.stash_category_count, 1);
    assert_eq!(summary.valid_currency_rate_count, 2);
    assert_eq!(summary.currency_category_count, 2);
    assert_eq!(
        summary.latest_currency_observation_at,
        Some(expected_latest_valid_rate_at)
    );
    let currency_summary = service.currency_summary("Dashboard League").await.unwrap();
    assert_eq!(currency_summary.len(), 2);
    assert!(currency_summary.iter().all(|row| row
        .current_exchange_rate
        .is_some_and(|rate| rate.is_finite() && rate > 0.0)));
    assert!(currency_summary
        .iter()
        .any(|row| row.current_exchange_rate == Some(1.5) && row.reference_currency == "divine"));
    assert!(currency_summary
        .iter()
        .any(|row| row.current_exchange_rate == Some(0.5) && row.reference_currency == "divine"));
    assert_eq!(summary.price_snapshot_count, 4);
    assert_eq!(summary.historical_item_count, 2);
    assert_eq!(
        summary.freshness,
        crate::analytics::AnalyticsStatus::Available
    );
    let movers = service.movers("Dashboard League", 7).await.unwrap();
    assert_eq!(movers.increases.len(), 1);
    assert_eq!(movers.increases[0].item_id, "stash:unique_weapons:one");
    assert!((movers.increases[0].percentage_change - 25.0).abs() < 0.001);
    let activity = service.activity("Dashboard League", 7).await.unwrap();
    assert_eq!(
        activity.iter().map(|row| row.price_snapshots).sum::<i64>(),
        2
    );
    drop(service);
    drop(database);
    clean(&path).await;
}

fn now_seconds() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_secs() as i64
}
