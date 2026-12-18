use sha2::{Digest, Sha256};
use sqlx::{sqlite::SqliteConnectOptions, SqlitePool};
use std::{
    io::Write,
    net::TcpListener,
    process::{Command, Stdio},
    time::{Duration, SystemTime, UNIX_EPOCH},
};

const HTTP_TOKEN: &str = "phase05-http-test-bearer-token";

async fn seed_client(
    database: &std::path::Path,
    client_id: &str,
    client_type: &str,
    permissions: &[&str],
) {
    let options = SqliteConnectOptions::new()
        .filename(database)
        .create_if_missing(true)
        .foreign_keys(true);
    let pool = SqlitePool::connect_with(options).await.unwrap();
    sqlx::migrate!("./migrations").run(&pool).await.unwrap();
    sqlx::query("INSERT INTO mcp_clients(client_id,display_name,client_type) VALUES(?,?,?)")
        .bind(client_id)
        .bind("Integration test")
        .bind(client_type)
        .execute(&pool)
        .await
        .unwrap();
    for permission in permissions {
        sqlx::query(
            "INSERT INTO mcp_client_permissions(client_id,permission,allowed) VALUES(?,?,1)",
        )
        .bind(client_id)
        .bind(permission)
        .execute(&pool)
        .await
        .unwrap();
    }
    if client_type == "http" {
        let hash: [u8; 32] = Sha256::digest(HTTP_TOKEN.as_bytes()).into();
        sqlx::query("INSERT INTO client_credentials(credential_id,client_id,token_hash) VALUES('integration-credential',?,?)")
            .bind(client_id).bind(hash.as_slice()).execute(&pool).await.unwrap();
    }
    pool.close().await;
}

async fn seed_attribute_fixtures(database: &std::path::Path) {
    let options = SqliteConnectOptions::new()
        .filename(database)
        .foreign_keys(true);
    let pool = SqlitePool::connect_with(options).await.unwrap();
    sqlx::query(
        "INSERT INTO leagues(league_id,name) VALUES('Attribute League','Attribute League')",
    )
    .execute(&pool)
    .await
    .unwrap();
    sqlx::query("INSERT OR IGNORE INTO data_sources(source_id,name,base_url) VALUES('poe_ninja','poe.ninja','https://poe.ninja')")
        .execute(&pool).await.unwrap();
    sqlx::query("INSERT OR IGNORE INTO market_categories(category_id,display_name,api_category,collection_type) VALUES('unique_weapons','Unique Weapons','unique_weapons','stash')")
        .execute(&pool).await.unwrap();
    sqlx::query("INSERT INTO market_items(item_id,item_name,base_type,category_id,metadata_json) VALUES('attribute-item','Sample Blade','Runic Blade','unique_weapons', '{\"explicitModifiers\":[{\"text\":\"Adds 10 to 20 damage\",\"range\":[10,20]}]}'),('attribute-item-no-metadata','Unknown Blade','Broad Sword','unique_weapons',NULL)")
        .execute(&pool).await.unwrap();
    sqlx::query("INSERT INTO current_market_prices(item_id,league_id,source_id,category_id,primary_value,reference_currency,listing_count,observed_at) VALUES('attribute-item','Attribute League','poe_ninja','unique_weapons',10,'divine',1,strftime('%Y-%m-%dT%H:%M:%fZ','now')),('attribute-item-no-metadata','Attribute League','poe_ninja','unique_weapons',5,'divine',1,strftime('%Y-%m-%dT%H:%M:%fZ','now'))")
        .execute(&pool).await.unwrap();
    pool.close().await;
}

fn temporary_database(label: &str) -> std::path::PathBuf {
    let unique = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("system clock is available")
        .as_nanos();
    std::env::temp_dir().join(format!(
        "thoth-mcp-{label}-{}-{unique}.sqlite3",
        std::process::id()
    ))
}

fn rpc(id: u64, method: &str, params: serde_json::Value) -> serde_json::Value {
    serde_json::json!({"jsonrpc":"2.0","id":id,"method":method,"params":params})
}

fn protocol_requests() -> Vec<serde_json::Value> {
    vec![
        rpc(
            1,
            "initialize",
            serde_json::json!({
                "protocolVersion":"2025-11-25",
                "capabilities":{},
                "clientInfo":{"name":"thoth-phase04-tests","version":"1"}
            }),
        ),
        serde_json::json!({"jsonrpc":"2.0","method":"notifications/initialized"}),
        rpc(2, "tools/list", serde_json::json!({})),
        rpc(3, "resources/list", serde_json::json!({})),
        rpc(
            4,
            "resources/read",
            serde_json::json!({"uri":"thoth://configuration/summary"}),
        ),
        rpc(
            5,
            "tools/call",
            serde_json::json!({"name":"get_leagues","arguments":{}}),
        ),
        rpc(
            6,
            "tools/call",
            serde_json::json!({"name":"get_data_sources","arguments":{}}),
        ),
        rpc(
            7,
            "resources/read",
            serde_json::json!({"uri":"thoth://market/overview"}),
        ),
    ]
}

#[tokio::test]
async fn stdio_supports_initialization_tools_resources_and_keeps_stdout_protocol_only() {
    let database = temporary_database("stdio");
    seed_client(
        &database,
        "stdio-test",
        "stdio",
        &["market.read", "sources.read", "collection.status.read"],
    )
    .await;
    let mut child = Command::new(env!("CARGO_BIN_EXE_thoth-mcp"))
        .arg("--stdio")
        .env("THOTH_DATABASE_PATH", &database)
        .env("THOTH_MCP_CLIENT_ID", "stdio-test")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("start MCP stdio server");
    {
        let stdin = child.stdin.as_mut().expect("child stdin");
        for request in protocol_requests() {
            writeln!(stdin, "{}", request).expect("write MCP request");
        }
    }
    drop(child.stdin.take());
    let output = child
        .wait_with_output()
        .expect("wait for MCP server shutdown");
    assert!(
        output.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let responses = String::from_utf8(output.stdout)
        .expect("MCP stdout is UTF-8")
        .lines()
        .map(|line| {
            serde_json::from_str::<serde_json::Value>(line).expect("stdout contains only JSON-RPC")
        })
        .collect::<Vec<_>>();
    assert_eq!(
        responses.len(),
        7,
        "notifications must not receive responses"
    );
    let response = |id| {
        responses
            .iter()
            .find(|response| response["id"] == id)
            .unwrap()
    };
    assert!(response(1)["result"]["capabilities"]["tools"].is_object());
    let tools = response(2)["result"]["tools"].as_array().unwrap();
    assert!(tools
        .iter()
        .any(|tool| tool["name"] == "convert_item_price"));
    let attributes_tool = tools
        .iter()
        .find(|tool| tool["name"] == "get_item_attributes")
        .expect("item attributes MCP tool is discoverable");
    assert_eq!(
        attributes_tool["inputSchema"]["required"],
        serde_json::json!(["itemId", "leagueId", "categoryId"])
    );
    assert!(tools
        .iter()
        .all(|tool| tool["inputSchema"].is_object() && tool["outputSchema"].is_object()));
    let resources = response(3)["result"]["resources"].as_array().unwrap();
    assert!(resources
        .iter()
        .any(|resource| resource["uri"] == "thoth://configuration/summary"));
    assert!(response(4).to_string().contains("local SQLite"));
    let empty_market_resource: serde_json::Value = serde_json::from_str(
        response(7)["result"]["contents"][0]["text"]
            .as_str()
            .expect("market overview resource text"),
    )
    .expect("market overview resource is JSON");
    assert!(empty_market_resource["retrievedAt"].as_i64().is_some());
    assert!(empty_market_resource["observationTimestamp"].is_null());
    assert_eq!(
        empty_market_resource["qualityStatus"],
        "unavailableSourceData"
    );
    assert!(empty_market_resource["data"]["leagues"]
        .as_array()
        .unwrap()
        .is_empty());
    assert!(response(5)["result"]["structuredContent"]["data"].is_array());
    assert!(response(6)["result"]["structuredContent"]["data"].is_object());
    assert!(String::from_utf8_lossy(&output.stderr).contains("listening") == false);
    let _ = std::fs::remove_file(&database);
}

#[tokio::test]
async fn streamable_http_initializes_and_serves_tools_and_resources_on_loopback() {
    let database = temporary_database("http");
    seed_client(
        &database,
        "http-test",
        "http",
        &["market.read", "sources.read", "collection.status.read"],
    )
    .await;
    seed_attribute_fixtures(&database).await;
    let probe = TcpListener::bind(("127.0.0.1", 0)).expect("reserve local port");
    let port = probe.local_addr().unwrap().port();
    drop(probe);
    let mut child = Command::new(env!("CARGO_BIN_EXE_thoth-mcp"))
        .arg("--http")
        .env("THOTH_DATABASE_PATH", &database)
        .env("THOTH_MCP_PORT", port.to_string())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .expect("start MCP HTTP server");
    let client = reqwest::Client::new();
    let endpoint = format!("http://127.0.0.1:{port}/mcp");
    let mut ready = false;
    for _ in 0..50 {
        if tokio::net::TcpStream::connect(("127.0.0.1", port))
            .await
            .is_ok()
        {
            ready = true;
            break;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    assert!(
        ready,
        "MCP HTTP server did not bind to the loopback listener"
    );

    let missing_auth = client
        .post(&endpoint)
        .header("origin", format!("http://127.0.0.1:{port}"))
        .header("accept", "application/json, text/event-stream")
        .json(&protocol_requests()[0])
        .send()
        .await
        .unwrap();
    assert_eq!(missing_auth.status(), reqwest::StatusCode::UNAUTHORIZED);

    let init = client
        .post(&endpoint)
        .bearer_auth(HTTP_TOKEN)
        .header("origin", format!("http://127.0.0.1:{port}"))
        .header("accept", "application/json, text/event-stream")
        .json(&protocol_requests()[0])
        .send()
        .await
        .expect("send initialize request");
    assert!(
        init.status().is_success(),
        "initialize status: {}",
        init.status()
    );
    let initialized: serde_json::Value = init.json().await.expect("parse initialize response");
    assert!(initialized["result"]["capabilities"]["tools"].is_object());

    let initialized_notification =
        serde_json::json!({"jsonrpc":"2.0","method":"notifications/initialized"});
    let notification = client
        .post(&endpoint)
        .bearer_auth(HTTP_TOKEN)
        .header("origin", format!("http://127.0.0.1:{port}"))
        .header("accept", "application/json, text/event-stream")
        .header("mcp-protocol-version", "2025-11-25")
        .json(&initialized_notification)
        .send()
        .await
        .expect("send initialized notification");
    assert!(notification.status().is_success());

    let list = rpc(2, "tools/list", serde_json::json!({}));
    let response = client
        .post(&endpoint)
        .bearer_auth(HTTP_TOKEN)
        .header("origin", format!("http://127.0.0.1:{port}"))
        .header("accept", "application/json, text/event-stream")
        .header("mcp-protocol-version", "2025-11-25")
        .json(&list)
        .send()
        .await
        .expect("send tools/list request");
    assert!(response.status().is_success());
    let tools: serde_json::Value = response.json().await.expect("parse tools/list response");
    assert!(tools["result"]["tools"]
        .as_array()
        .unwrap()
        .iter()
        .any(|tool| tool["name"] == "get_currency_rates"));

    let resource = rpc(
        3,
        "resources/read",
        serde_json::json!({"uri":"thoth://configuration/summary"}),
    );
    let response = client
        .post(&endpoint)
        .bearer_auth(HTTP_TOKEN)
        .header("origin", format!("http://127.0.0.1:{port}"))
        .header("accept", "application/json, text/event-stream")
        .header("mcp-protocol-version", "2025-11-25")
        .json(&resource)
        .send()
        .await
        .expect("send resources/read request");
    assert!(response.status().is_success());
    let resource: serde_json::Value = response
        .json()
        .await
        .expect("parse resources/read response");
    assert!(resource["result"]["contents"][0]["text"]
        .as_str()
        .unwrap()
        .contains("local SQLite"));

    let invalid_origin = client
        .post(&endpoint)
        .bearer_auth(HTTP_TOKEN)
        .header("origin", "https://untrusted.example")
        .header("accept", "application/json, text/event-stream")
        .header("mcp-protocol-version", "2025-11-25")
        .json(&rpc(4, "tools/list", serde_json::json!({})))
        .send()
        .await
        .expect("send rejected origin request");
    assert!(!invalid_origin.status().is_success());

    let second_client = reqwest::Client::new();
    let call = second_client
        .post(&endpoint)
        .bearer_auth(HTTP_TOKEN)
        .header("origin", format!("http://127.0.0.1:{port}"))
        .header("accept", "application/json, text/event-stream")
        .header("mcp-protocol-version", "2025-11-25")
        .json(&rpc(
            5,
            "tools/call",
            serde_json::json!({"name":"get_leagues","arguments":{}}),
        ))
        .send()
        .await
        .expect("call a read-only tool from a second HTTP client");
    assert!(call.status().is_success());
    let call: serde_json::Value = call.json().await.expect("parse tools/call result");
    assert!(call["result"]["structuredContent"]["data"].is_array());

    let attributes_call = |id, item_id: &str| {
        rpc(
            id,
            "tools/call",
            serde_json::json!({
                "name":"get_item_attributes",
                "arguments":{"itemId":item_id,"leagueId":"Attribute League","categoryId":"unique_weapons"}
            }),
        )
    };
    let attributes = client
        .post(&endpoint)
        .bearer_auth(HTTP_TOKEN)
        .header("origin", format!("http://127.0.0.1:{port}"))
        .header("accept", "application/json, text/event-stream")
        .header("mcp-protocol-version", "2025-11-25")
        .json(&attributes_call(7, "attribute-item"))
        .send()
        .await
        .unwrap()
        .json::<serde_json::Value>()
        .await
        .unwrap();
    assert_eq!(
        attributes["result"]["structuredContent"]["data"]["explicitModifiers"][0]["text"],
        "Adds 10 to 20 damage"
    );
    let missing_metadata = client
        .post(&endpoint)
        .bearer_auth(HTTP_TOKEN)
        .header("origin", format!("http://127.0.0.1:{port}"))
        .header("accept", "application/json, text/event-stream")
        .header("mcp-protocol-version", "2025-11-25")
        .json(&attributes_call(8, "attribute-item-no-metadata"))
        .send()
        .await
        .unwrap()
        .json::<serde_json::Value>()
        .await
        .unwrap();
    assert_eq!(
        missing_metadata["result"]["structuredContent"]["data"]["metadataStatus"],
        "unavailable"
    );
    let invalid_item = client
        .post(&endpoint)
        .bearer_auth(HTTP_TOKEN)
        .header("origin", format!("http://127.0.0.1:{port}"))
        .header("accept", "application/json, text/event-stream")
        .header("mcp-protocol-version", "2025-11-25")
        .json(&attributes_call(9, ""))
        .send()
        .await
        .unwrap()
        .json::<serde_json::Value>()
        .await
        .unwrap();
    assert!(invalid_item["error"].is_object() || invalid_item["result"]["isError"] == true);
    let pool = SqlitePool::connect_with(SqliteConnectOptions::new().filename(&database))
        .await
        .unwrap();
    let collection_jobs: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM collection_jobs")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(
        collection_jobs, 0,
        "attribute lookup must not trigger collection"
    );
    pool.close().await;

    let invalid_request = client
        .post(&endpoint)
        .bearer_auth(HTTP_TOKEN)
        .header("origin", format!("http://127.0.0.1:{port}"))
        .header("accept", "application/json, text/event-stream")
        .header("mcp-protocol-version", "2025-11-25")
        .json(&rpc(6, "method/that/does/not/exist", serde_json::json!({})))
        .send()
        .await
        .expect("send invalid MCP method");
    assert!(invalid_request.status().is_success());
    let invalid_result: serde_json::Value = invalid_request
        .json()
        .await
        .expect("parse predictable MCP error response");
    assert!(invalid_result["error"].is_object());

    child.kill().expect("stop local MCP test server");
    let _ = child.wait();
    let _ = std::fs::remove_file(&database);
}
