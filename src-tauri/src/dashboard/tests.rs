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
    sqlx::query("INSERT INTO market_items(item_id,item_name,category_id) VALUES('exchange:currency:valid','Valid Orb','currency'),('exchange:fragments:infinite','Infinite Orb','fragments')")
        .execute(&database.pool).await.unwrap();
    sqlx::query("INSERT INTO currency_rates(item_id,league_id,source_id,category_id,currency_id,currency_name,reference_currency,exchange_rate,primary_value,observed_at) VALUES('exchange:currency:valid','Dashboard League','poe_ninja','currency','valid','Valid Orb','divine',1.5,1,strftime('%Y-%m-%dT%H:%M:%SZ','now'))")
        .execute(&database.pool).await.unwrap();
    sqlx::query("INSERT INTO currency_rates(item_id,league_id,source_id,category_id,currency_id,currency_name,reference_currency,exchange_rate,primary_value,observed_at) VALUES('exchange:fragments:infinite','Dashboard League','poe_ninja','fragments','infinite','Infinite Orb','divine',1.0e999,1,strftime('%Y-%m-%dT%H:%M:%SZ','now'))")
        .execute(&database.pool).await.unwrap();

    let summary = service.summary("Dashboard League").await.unwrap();
    assert_eq!(summary.item_count, 2);
    assert_eq!(summary.stash_category_count, 1);
    assert_eq!(summary.valid_currency_rate_count, 1);
    assert_eq!(summary.currency_category_count, 1);
    let currency_summary = service.currency_summary("Dashboard League").await.unwrap();
    assert_eq!(currency_summary.len(), 1);
    assert_eq!(currency_summary[0].current_exchange_rate, Some(1.5));
    assert_eq!(currency_summary[0].reference_currency, "divine");
    assert_eq!(currency_summary[0].analytics.latest_exchange_rate, None);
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
