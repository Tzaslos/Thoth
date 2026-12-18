use std::time::{SystemTime, UNIX_EPOCH};

use super::{MarketExplorerFilters, MarketExplorerService};
use crate::db::Database;

fn test_path() -> std::path::PathBuf {
    let id = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    std::env::temp_dir().join(format!(
        "thoth-explorer-{}-{id}.sqlite3",
        std::process::id()
    ))
}

async fn clean(path: &std::path::Path) {
    let _ = std::fs::remove_file(path);
    let _ = std::fs::remove_file(path.with_extension("sqlite3-wal"));
    let _ = std::fs::remove_file(path.with_extension("sqlite3-shm"));
}

fn filters() -> MarketExplorerFilters {
    MarketExplorerFilters {
        league_id: "Explorer League".into(),
        category_id: None,
        reference_currency: None,
        search: None,
        min_value: None,
        max_value: None,
        min_listings: None,
        freshness: None,
        sort_by: None,
        sort_direction: None,
        page: None,
        page_size: None,
    }
}

async fn add_item(
    database: &Database,
    item_id: &str,
    name: &str,
    base_type: &str,
    category: &str,
    value: f64,
    reference: &str,
    listings: i64,
    observed: &str,
) {
    sqlx::query(
        "INSERT INTO market_items(item_id,item_name,base_type,category_id) VALUES(?,?,?,?)",
    )
    .bind(item_id)
    .bind(name)
    .bind(base_type)
    .bind(category)
    .execute(&database.pool)
    .await
    .unwrap();
    sqlx::query("INSERT INTO current_market_prices(item_id,league_id,source_id,category_id,primary_value,reference_currency,listing_count,observed_at) VALUES(?,'Explorer League','poe_ninja',?,?,?,?,?)")
        .bind(item_id).bind(category).bind(value).bind(reference).bind(listings).bind(observed).execute(&database.pool).await.unwrap();
}

#[tokio::test]
async fn explorer_filters_search_sorts_paginates_and_uses_indexed_league_category_lookup() {
    let path = test_path();
    let database = Database::connect(&path).await.unwrap();
    sqlx::query("INSERT INTO leagues(league_id,name) VALUES('Explorer League','Explorer League')")
        .execute(&database.pool)
        .await
        .unwrap();
    add_item(
        &database,
        "item:weapon:a",
        "Ashen Edge",
        "Runic Fork",
        "unique_weapons",
        20.0,
        "divine",
        12,
        "2026-12-17T12:00:00Z",
    )
    .await;
    add_item(
        &database,
        "item:weapon:b",
        "Gilded Blade",
        "Broad Sword",
        "unique_weapons",
        50.0,
        "divine",
        4,
        "2026-12-16T12:00:00Z",
    )
    .await;
    add_item(
        &database,
        "item:armour:c",
        "Ashen Mantle",
        "Runic Armour",
        "unique_armours",
        10.0,
        "chaos",
        30,
        "2026-12-17T12:00:00Z",
    )
    .await;
    let service = MarketExplorerService::new(database.clone());

    let mut query = filters();
    query.search = Some("RUNIC".into());
    query.category_id = Some("unique_weapons".into());
    let found = service.search(query.clone()).await.unwrap();
    assert_eq!(found.total_records, 1);
    assert_eq!(found.items[0].item_id, "item:weapon:a");

    query.search = Some("ashen".into());
    query.category_id = Some("unique_weapons".into());
    query.reference_currency = Some("divine".into());
    query.min_value = Some(15.0);
    query.max_value = Some(25.0);
    query.min_listings = Some(10);
    let filtered = service.search(query).await.unwrap();
    assert_eq!(filtered.total_records, 1);
    assert_eq!(
        filtered.items[0].reference_currency.as_deref(),
        Some("divine")
    );

    let mut page = filters();
    page.sort_by = Some("highestValue".into());
    page.reference_currency = Some("divine".into());
    page.sort_direction = Some("desc".into());
    page.page_size = Some(1);
    page.page = Some(1);
    let first = service.search(page.clone()).await.unwrap();
    assert_eq!(first.page_size, 1);
    assert_eq!(first.total_records, 2);
    assert_eq!(first.total_pages, 2);
    assert_eq!(first.items[0].item_id, "item:weapon:b");
    page.page = Some(2);
    assert_eq!(
        service.search(page).await.unwrap().items[0].item_id,
        "item:weapon:a"
    );

    let plan = sqlx::query_as::<_, (i64, i64, i64, String)>("EXPLAIN QUERY PLAN SELECT item_id FROM current_market_prices WHERE league_id=? AND category_id=? ORDER BY item_id LIMIT 20")
        .bind("Explorer League").bind("unique_weapons").fetch_all(&database.pool).await.unwrap();
    assert!(
        plan.iter()
            .any(|(_, _, _, detail)| detail.contains("idx_current_prices_league_category")),
        "query plan should use the existing league/category index: {plan:?}"
    );

    let mut invalid = filters();
    invalid.min_value = Some(30.0);
    invalid.max_value = Some(10.0);
    assert!(service.search(invalid).await.is_err());
    let mut maximum = filters();
    maximum.page_size = Some(500);
    assert_eq!(service.search(maximum).await.unwrap().page_size, 100);
    drop(service);
    drop(database);
    clean(&path).await;
}

#[tokio::test]
async fn local_attribute_lookup_validates_scope_and_returns_metadata_freshness() {
    let path = test_path();
    let database = Database::connect(&path).await.unwrap();
    sqlx::query("INSERT INTO leagues(league_id,name) VALUES('Explorer League','Explorer League')")
        .execute(&database.pool)
        .await
        .unwrap();
    add_item(
        &database,
        "item:weapon:attributes",
        "Attribute Blade",
        "Runic Blade",
        "unique_weapons",
        42.0,
        "divine",
        3,
        "2026-12-17T12:00:00Z",
    )
    .await;
    sqlx::query("UPDATE market_items SET metadata_json=?,updated_at='2026-12-17T12:00:00Z' WHERE item_id=?")
        .bind(r#"{"variant":"Dusk","corrupted":true,"implicitModifiers":[{"text":"Implicit"}],"unknown":{"retained":7}}"#)
        .bind("item:weapon:attributes")
        .execute(&database.pool)
        .await
        .unwrap();
    let service = MarketExplorerService::new(database.clone());
    let attributes = service
        .attributes(
            "item:weapon:attributes",
            "Explorer League",
            "unique_weapons",
        )
        .await
        .unwrap()
        .unwrap();
    assert!(attributes.metadata_available);
    assert_eq!(attributes.metadata_status, "available");
    assert_eq!(attributes.variant.as_ref().unwrap(), "Dusk");
    assert_eq!(
        attributes.implicit_modifiers.as_ref().unwrap()[0]["text"],
        "Implicit"
    );
    assert_eq!(attributes.freshness, "stale");
    assert!(service
        .attributes("missing", "Explorer League", "unique_weapons")
        .await
        .unwrap()
        .is_none());
    assert!(service
        .attributes("item:weapon:attributes", "Explorer League", "currency")
        .await
        .unwrap()
        .is_none());
    assert!(service
        .attributes("", "Explorer League", "unique_weapons")
        .await
        .is_err());

    sqlx::query("UPDATE current_market_prices SET observed_at=strftime('%Y-%m-%dT%H:%M:%fZ','now') WHERE item_id=?")
        .bind("item:weapon:attributes")
        .execute(&database.pool)
        .await
        .unwrap();
    sqlx::query(
        "UPDATE market_items SET updated_at=strftime('%Y-%m-%dT%H:%M:%fZ','now') WHERE item_id=?",
    )
    .bind("item:weapon:attributes")
    .execute(&database.pool)
    .await
    .unwrap();
    assert_eq!(
        service
            .attributes(
                "item:weapon:attributes",
                "Explorer League",
                "unique_weapons"
            )
            .await
            .unwrap()
            .unwrap()
            .freshness,
        "available"
    );
    sqlx::query("UPDATE market_items SET metadata_json=? WHERE item_id=?")
        .bind("{broken")
        .bind("item:weapon:attributes")
        .execute(&database.pool)
        .await
        .unwrap();
    let detail = service
        .detail(
            "item:weapon:attributes",
            "Explorer League",
            "unique_weapons",
            None,
        )
        .await
        .unwrap()
        .unwrap();
    assert_eq!(detail.attributes.metadata_status, "invalid_json");
    assert!(detail.current_valuation.is_some());
    drop(database);
    clean(&path).await;
}

#[tokio::test]
async fn valuation_sort_and_bounds_require_one_reference_currency() {
    let path = test_path();
    let database = Database::connect(&path).await.unwrap();
    sqlx::query("INSERT INTO leagues(league_id,name) VALUES('Explorer League','Explorer League')")
        .execute(&database.pool)
        .await
        .unwrap();
    add_item(
        &database,
        "item:currency:divine",
        "Divine Item",
        "Runic Fork",
        "unique_weapons",
        20.0,
        "divine",
        12,
        "2026-12-17T12:00:00Z",
    )
    .await;
    add_item(
        &database,
        "item:currency:chaos",
        "Chaos Item",
        "Broad Sword",
        "unique_weapons",
        500.0,
        "chaos",
        4,
        "2026-12-16T12:00:00Z",
    )
    .await;
    let service = MarketExplorerService::new(database.clone());

    for sort_by in ["lowestValue", "highestValue"] {
        let mut query = filters();
        query.sort_by = Some(sort_by.into());
        let error = service.search(query).await.unwrap_err().to_string();
        assert!(error.contains("select a reference currency"), "{error}");
    }
    for (min_value, max_value) in [(Some(10.0), None), (None, Some(100.0))] {
        let mut query = filters();
        query.min_value = min_value;
        query.max_value = max_value;
        let error = service.search(query).await.unwrap_err().to_string();
        assert!(error.contains("select a reference currency"), "{error}");
    }

    for sort_by in ["name", "highestListings", "lowestListings", "recent"] {
        let mut query = filters();
        query.sort_by = Some(sort_by.into());
        assert_eq!(service.search(query).await.unwrap().total_records, 2);
    }

    let mut same_currency = filters();
    same_currency.reference_currency = Some("divine".into());
    same_currency.sort_by = Some("highestValue".into());
    same_currency.min_value = Some(15.0);
    assert_eq!(
        service.search(same_currency).await.unwrap().total_records,
        1
    );

    drop(service);
    drop(database);
    clean(&path).await;
}
