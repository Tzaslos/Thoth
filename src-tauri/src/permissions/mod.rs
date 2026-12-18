use axum::{
    body::Body,
    extract::State,
    http::{header, Request, StatusCode},
    middleware::Next,
    response::Response,
};
use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine};
use serde::Serialize;
use sha2::{Digest, Sha256};
use sqlx::Row;
use subtle::ConstantTimeEq;
use uuid::Uuid;

use crate::{db::Database, error::AppError};

pub const PERMISSIONS: &[&str] = &[
    "market.read",
    "market.history.read",
    "market.analytics.read",
    "market.refresh",
    "sources.read",
    "collection.status.read",
    "watchlist.read",
    "watchlist.write",
    "watchlist.analytics.read",
];

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ClientIdentity {
    pub client_id: String,
    pub transport: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct McpClient {
    pub client_id: String,
    pub display_name: String,
    pub client_type: String,
    pub enabled: bool,
    pub registered_at: String,
    pub last_connected_at: Option<String>,
    pub permissions: Vec<ClientPermission>,
    pub poe_ninja_refresh_approved: bool,
    pub credential_status: String,
    pub credential_expires_at: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ClientPermission {
    pub permission: String,
    pub allowed: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Approval {
    pub approval_id: String,
    pub client_id: String,
    pub transport: String,
    pub source_id: String,
    pub operation: String,
    pub league_id: String,
    pub category_ids: Vec<String>,
    pub status: String,
    pub requested_at: String,
    pub expires_at: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AuditEvent {
    pub audit_id: i64,
    pub client_id: Option<String>,
    pub transport: String,
    pub operation: String,
    pub source_id: Option<String>,
    pub league_id: Option<String>,
    pub decision: String,
    pub approval_id: Option<String>,
    pub http_status: Option<i64>,
    pub duration_ms: Option<i64>,
    pub failure_classification: Option<String>,
    pub recorded_at: String,
}

#[derive(Debug, Clone)]
pub enum RefreshDecision {
    Denied(&'static str),
    Pending(Approval),
    Allowed,
}

#[derive(Clone)]
pub struct PermissionService {
    database: Database,
}

impl PermissionService {
    pub fn new(database: Database) -> Self {
        Self { database }
    }

    pub async fn clients(&self) -> Result<Vec<McpClient>, AppError> {
        let rows = sqlx::query("SELECT c.client_id,c.display_name,c.client_type,c.enabled,c.registered_at,c.last_connected_at, CASE WHEN c.client_type='stdio' THEN 'not_required' WHEN EXISTS(SELECT 1 FROM client_credentials x WHERE x.client_id=c.client_id AND x.revoked_at IS NULL AND (x.expires_at IS NULL OR x.expires_at > strftime('%Y-%m-%dT%H:%M:%fZ','now'))) THEN 'active' ELSE 'missing' END AS credential_status, (SELECT max(x.expires_at) FROM client_credentials x WHERE x.client_id=c.client_id AND x.revoked_at IS NULL) AS credential_expires_at, EXISTS(SELECT 1 FROM network_source_grants g WHERE g.client_id=c.client_id AND g.source_id='poe_ninja' AND g.operation='market_refresh') AS poe_ninja_refresh_approved FROM mcp_clients c ORDER BY c.display_name")
            .fetch_all(&self.database.pool).await?;
        let mut output = Vec::with_capacity(rows.len());
        for row in rows {
            let client_id: String = row.try_get("client_id")?;
            let permissions = sqlx::query_as::<_, (String, bool)>("SELECT permission, allowed FROM mcp_client_permissions WHERE client_id=? ORDER BY permission")
                .bind(&client_id).fetch_all(&self.database.pool).await?.into_iter()
                .map(|(permission, allowed)| ClientPermission { permission, allowed }).collect();
            output.push(McpClient {
                client_id,
                display_name: row.try_get("display_name")?,
                client_type: row.try_get("client_type")?,
                enabled: row.try_get("enabled")?,
                registered_at: row.try_get("registered_at")?,
                last_connected_at: row.try_get("last_connected_at")?,
                permissions,
                credential_status: row.try_get("credential_status")?,
                credential_expires_at: row.try_get("credential_expires_at")?,
                poe_ninja_refresh_approved: row.try_get("poe_ninja_refresh_approved")?,
            });
        }
        Ok(output)
    }

    pub async fn register_client(
        &self,
        display_name: &str,
        client_type: &str,
    ) -> Result<McpClient, AppError> {
        if display_name.trim().is_empty()
            || display_name.len() > 160
            || !matches!(client_type, "stdio" | "http")
        {
            return Err(AppError::InvalidSetting(
                "invalid client name or type".into(),
            ));
        }
        let client_id = Uuid::new_v4().to_string();
        sqlx::query("INSERT INTO mcp_clients(client_id,display_name,client_type) VALUES(?,?,?)")
            .bind(&client_id)
            .bind(display_name.trim())
            .bind(client_type)
            .execute(&self.database.pool)
            .await?;
        sqlx::query("INSERT INTO network_audit(client_id,transport,operation,decision) VALUES(?,'desktop','client.register','completed')")
            .bind(&client_id).execute(&self.database.pool).await?;
        self.clients()
            .await?
            .into_iter()
            .find(|client| client.client_id == client_id)
            .ok_or_else(|| AppError::Collection("registered client could not be read".into()))
    }

    pub async fn set_client_enabled(&self, client_id: &str, enabled: bool) -> Result<(), AppError> {
        let result = sqlx::query("UPDATE mcp_clients SET enabled=? WHERE client_id=?")
            .bind(enabled)
            .bind(client_id)
            .execute(&self.database.pool)
            .await?;
        if result.rows_affected() == 0 {
            return Err(AppError::InvalidSetting("unknown MCP client".into()));
        }
        sqlx::query("INSERT INTO network_audit(client_id,transport,operation,decision) VALUES(?,'desktop','client.enable_state',?)")
            .bind(client_id).bind(if enabled { "allowed" } else { "revoked" }).execute(&self.database.pool).await?;
        Ok(())
    }

    pub async fn set_permission(
        &self,
        client_id: &str,
        permission: &str,
        allowed: bool,
    ) -> Result<(), AppError> {
        if !PERMISSIONS.contains(&permission) {
            return Err(AppError::InvalidSetting("unknown MCP permission".into()));
        }
        sqlx::query("INSERT INTO mcp_client_permissions(client_id,permission,allowed) VALUES(?,?,?) ON CONFLICT(client_id,permission) DO UPDATE SET allowed=excluded.allowed,updated_at=strftime('%Y-%m-%dT%H:%M:%fZ','now')")
            .bind(client_id).bind(permission).bind(allowed).execute(&self.database.pool).await?;
        sqlx::query("INSERT INTO network_audit(client_id,transport,operation,decision) VALUES(?,'desktop',?,?)")
            .bind(client_id).bind(format!("permission.{permission}")).bind(if allowed { "allowed" } else { "denied" }).execute(&self.database.pool).await?;
        Ok(())
    }

    pub async fn set_network_mode(&self, mode: &str) -> Result<(), AppError> {
        if !matches!(mode, "disabled" | "ask" | "approved_sources") {
            return Err(AppError::InvalidSetting(
                "network mode must be disabled, ask, or approved_sources".into(),
            ));
        }
        self.database.set_setting("ai_network_mode", mode).await
    }

    pub async fn set_source_grant(&self, client_id: &str, allowed: bool) -> Result<(), AppError> {
        if allowed {
            sqlx::query("INSERT INTO network_source_grants(client_id,source_id,operation) VALUES(?,'poe_ninja','market_refresh') ON CONFLICT DO NOTHING")
                .bind(client_id).execute(&self.database.pool).await?;
        } else {
            sqlx::query("DELETE FROM network_source_grants WHERE client_id=? AND source_id='poe_ninja' AND operation='market_refresh'")
                .bind(client_id).execute(&self.database.pool).await?;
        }
        sqlx::query("INSERT INTO network_audit(client_id,transport,operation,source_id,decision) VALUES(?,'desktop','network.source_grant','poe_ninja',?)")
            .bind(client_id).bind(if allowed { "allowed" } else { "denied" }).execute(&self.database.pool).await?;
        Ok(())
    }

    pub async fn request_refresh(
        &self,
        identity: &ClientIdentity,
        league_id: &str,
        categories: &[String],
        approval_id: Option<&str>,
    ) -> Result<RefreshDecision, AppError> {
        let mode = self
            .database
            .setting("ai_network_mode")
            .await?
            .unwrap_or_else(|| "disabled".into());
        if mode == "disabled" {
            self.audit_refresh(
                identity,
                league_id,
                categories,
                "denied",
                None,
                Some("network_disabled"),
            )
            .await?;
            return Ok(RefreshDecision::Denied(
                "AI initiated network access is disabled",
            ));
        }
        let grant: bool = sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM network_source_grants WHERE client_id=? AND source_id='poe_ninja' AND operation='market_refresh')")
            .bind(&identity.client_id).fetch_one(&self.database.pool).await?;
        if mode == "ask" && !grant {
            if let Some(id) = approval_id {
                let encoded = serde_json::to_string(categories).unwrap_or_else(|_| "[]".into());
                let mut tx = self.database.pool.begin().await?;
                let approval = sqlx::query("SELECT approval_id,client_id,transport,source_id,operation,league_id,category_ids_json,status,requested_at,expires_at FROM network_approvals WHERE approval_id=? AND client_id=? AND source_id='poe_ninja' AND operation='market_refresh' AND league_id=? AND category_ids_json=? AND status='approved' AND expires_at > strftime('%Y-%m-%dT%H:%M:%fZ','now')")
                    .bind(id).bind(&identity.client_id).bind(league_id).bind(&encoded).fetch_optional(&mut *tx).await?;
                if approval.is_none() {
                    self.audit_refresh(
                        identity,
                        league_id,
                        categories,
                        "denied",
                        Some(id),
                        Some("approval_not_bound_or_not_approved"),
                    )
                    .await?;
                    return Ok(RefreshDecision::Denied("approval is missing, expired, belongs to another client, or does not match this request"));
                }
                let result = sqlx::query("UPDATE network_approvals SET status='consumed',consumed_at=strftime('%Y-%m-%dT%H:%M:%fZ','now') WHERE approval_id=? AND status='approved'")
                    .bind(id).execute(&mut *tx).await?;
                if result.rows_affected() != 1 {
                    return Ok(RefreshDecision::Denied("approval has already been used"));
                }
                tx.commit().await?;
                self.audit_refresh(identity, league_id, categories, "approved", Some(id), None)
                    .await?;
                return Ok(RefreshDecision::Allowed);
            }
            let client_pending: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM network_approvals WHERE client_id=? AND status='pending' AND expires_at > strftime('%Y-%m-%dT%H:%M:%fZ','now')")
                .bind(&identity.client_id).fetch_one(&self.database.pool).await?;
            let global_pending: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM network_approvals WHERE status='pending' AND expires_at > strftime('%Y-%m-%dT%H:%M:%fZ','now')")
                .fetch_one(&self.database.pool).await?;
            if client_pending >= 3 || global_pending >= 20 {
                self.audit_refresh(
                    identity,
                    league_id,
                    categories,
                    "denied",
                    None,
                    Some("approval_queue_rate_limit"),
                )
                .await?;
                return Ok(RefreshDecision::Denied(
                    "network approval queue is at its request limit",
                ));
            }
            let approval_id = Uuid::new_v4().to_string();
            let encoded = serde_json::to_string(categories).unwrap_or_else(|_| "[]".into());
            sqlx::query("INSERT INTO network_approvals(approval_id,client_id,transport,source_id,operation,league_id,category_ids_json,status,expires_at) VALUES(?,?,?,'poe_ninja','market_refresh',?,?,'pending',strftime('%Y-%m-%dT%H:%M:%fZ','now','+5 minutes'))")
                .bind(&approval_id).bind(&identity.client_id).bind(&identity.transport).bind(league_id).bind(&encoded).execute(&self.database.pool).await?;
            self.audit_refresh(
                identity,
                league_id,
                categories,
                "pending",
                Some(&approval_id),
                None,
            )
            .await?;
            let approval = self
                .approvals(1)
                .await?
                .into_iter()
                .find(|item| item.approval_id == approval_id)
                .ok_or_else(|| AppError::Collection("approval request could not be read".into()))?;
            return Ok(RefreshDecision::Pending(approval));
        }
        if !grant {
            self.audit_refresh(
                identity,
                league_id,
                categories,
                "denied",
                None,
                Some("source_operation_not_approved"),
            )
            .await?;
            return Ok(RefreshDecision::Denied(
                "client has no approved poe.ninja market refresh grant",
            ));
        }
        let recent: bool = sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM network_audit WHERE client_id=? AND operation='request_market_refresh' AND decision='allowed' AND recorded_at > strftime('%Y-%m-%dT%H:%M:%fZ','now','-60 seconds'))")
            .bind(&identity.client_id).fetch_one(&self.database.pool).await?;
        let global_recent: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM network_audit WHERE operation='request_market_refresh' AND decision='allowed' AND recorded_at > strftime('%Y-%m-%dT%H:%M:%fZ','now','-60 seconds')")
            .fetch_one(&self.database.pool).await?;
        if recent || global_recent >= 10 {
            self.audit_refresh(
                identity,
                league_id,
                categories,
                "denied",
                None,
                Some("client_rate_limit"),
            )
            .await?;
            return Ok(RefreshDecision::Denied(
                "refresh rate limit reached; retry after one minute",
            ));
        }
        self.audit_refresh(identity, league_id, categories, "allowed", None, None)
            .await?;
        Ok(RefreshDecision::Allowed)
    }

    pub async fn complete_refresh(
        &self,
        identity: &ClientIdentity,
        league_id: &str,
        categories: &[String],
        duration_ms: i64,
        success: bool,
    ) -> Result<(), AppError> {
        let encoded = serde_json::to_string(categories).unwrap_or_else(|_| "[]".into());
        sqlx::query("INSERT INTO network_audit(client_id,transport,operation,source_id,league_id,category_ids_json,decision,duration_ms,failure_classification) VALUES(?,?,'request_market_refresh','poe_ninja',?,?,?, ?,?)")
            .bind(&identity.client_id).bind(&identity.transport).bind(league_id).bind(encoded)
            .bind(if success { "allowed" } else { "failed" }).bind(duration_ms)
            .bind(if success { None::<&str> } else { Some("collection_failed") })
            .execute(&self.database.pool).await?;
        Ok(())
    }

    async fn audit_refresh(
        &self,
        identity: &ClientIdentity,
        league_id: &str,
        categories: &[String],
        decision: &str,
        approval_id: Option<&str>,
        failure: Option<&str>,
    ) -> Result<(), AppError> {
        let encoded = serde_json::to_string(categories).unwrap_or_else(|_| "[]".into());
        let approval_id = if let Some(id) = approval_id {
            sqlx::query_scalar::<_, bool>(
                "SELECT EXISTS(SELECT 1 FROM network_approvals WHERE approval_id=?)",
            )
            .bind(id)
            .fetch_one(&self.database.pool)
            .await?
            .then_some(id)
        } else {
            None
        };
        sqlx::query("INSERT INTO network_audit(client_id,transport,operation,source_id,league_id,category_ids_json,decision,approval_id,failure_classification) VALUES(?,?,'request_market_refresh','poe_ninja',?,?,?,?,?)")
            .bind(&identity.client_id).bind(&identity.transport).bind(league_id).bind(encoded)
            .bind(decision).bind(approval_id).bind(failure).execute(&self.database.pool).await?;
        Ok(())
    }

    pub async fn issue_credential(
        &self,
        client_id: &str,
        rotate: bool,
        expires_in_days: Option<u32>,
    ) -> Result<String, AppError> {
        if expires_in_days.is_some_and(|days| !(1..=3650).contains(&days)) {
            return Err(AppError::InvalidSetting(
                "credential expiry must be between 1 and 3650 days".into(),
            ));
        }
        let client = sqlx::query_as::<_, (String,)>(
            "SELECT client_type FROM mcp_clients WHERE client_id=? AND enabled=1",
        )
        .bind(client_id)
        .fetch_optional(&self.database.pool)
        .await?
        .ok_or_else(|| AppError::InvalidSetting("unknown or disabled MCP client".into()))?;
        if client.0 != "http" {
            return Err(AppError::InvalidSetting(
                "bearer credentials are only used by HTTP clients".into(),
            ));
        }
        let mut bytes = [0u8; 64];
        bytes[..32].copy_from_slice(Uuid::new_v4().as_bytes());
        bytes[32..].copy_from_slice(Uuid::new_v4().as_bytes());
        let token = URL_SAFE_NO_PAD.encode(bytes);
        let credential_id = Uuid::new_v4().to_string();
        let hash: [u8; 32] = Sha256::digest(token.as_bytes()).into();
        let entry = keyring::Entry::new("THOTH", &credential_id).map_err(|_| {
            AppError::Collection("Windows Credential Manager could not be opened".into())
        })?;
        entry.set_password(&token).map_err(|_| {
            AppError::Collection(
                "credential could not be stored in Windows Credential Manager".into(),
            )
        })?;
        let old_ids = if rotate {
            sqlx::query_scalar::<_, String>("SELECT credential_id FROM client_credentials WHERE client_id=? AND revoked_at IS NULL")
                .bind(client_id).fetch_all(&self.database.pool).await?
        } else {
            Vec::new()
        };
        let mut tx = self.database.pool.begin().await?;
        if rotate {
            sqlx::query("UPDATE client_credentials SET revoked_at=strftime('%Y-%m-%dT%H:%M:%fZ','now') WHERE client_id=? AND revoked_at IS NULL")
                .bind(client_id).execute(&mut *tx).await?;
        }
        let expiry = expires_in_days.map(i64::from);
        sqlx::query("INSERT INTO client_credentials(credential_id,client_id,token_hash,expires_at) VALUES(?,?,?,CASE WHEN ? IS NULL THEN NULL ELSE strftime('%Y-%m-%dT%H:%M:%fZ','now','+' || ? || ' days') END)")
        .bind(&credential_id)
        .bind(client_id)
        .bind(hash.as_slice())
        .bind(expiry)
        .bind(expiry)
        .execute(&mut *tx)
        .await?;
        tx.commit().await?;
        for old_id in old_ids {
            delete_os_credential(&old_id);
        }
        sqlx::query("INSERT INTO network_audit(client_id,transport,operation,decision) VALUES(?,'desktop',?, 'completed')")
            .bind(client_id).bind(if rotate { "credential.rotate" } else { "credential.issue" }).execute(&self.database.pool).await?;
        Ok(token)
    }

    pub async fn revoke_credentials(&self, client_id: &str) -> Result<(), AppError> {
        let credential_ids = sqlx::query_scalar::<_, String>(
            "SELECT credential_id FROM client_credentials WHERE client_id=? AND revoked_at IS NULL",
        )
        .bind(client_id)
        .fetch_all(&self.database.pool)
        .await?;
        sqlx::query("UPDATE client_credentials SET revoked_at=strftime('%Y-%m-%dT%H:%M:%fZ','now') WHERE client_id=? AND revoked_at IS NULL")
            .bind(client_id).execute(&self.database.pool).await?;
        for credential_id in credential_ids {
            delete_os_credential(&credential_id);
        }
        sqlx::query("INSERT INTO network_audit(client_id,transport,operation,decision) VALUES(?,'desktop','credential.revoke','revoked')")
            .bind(client_id).execute(&self.database.pool).await?;
        Ok(())
    }

    pub async fn authorize(
        &self,
        identity: &ClientIdentity,
        permission: &str,
    ) -> Result<bool, AppError> {
        let system_assistant =
            identity.client_id == "thoth-desktop-assistant" && identity.transport == "desktop";
        if system_assistant {
            let identity_enabled: Option<bool> = sqlx::query_scalar(
                "SELECT enabled FROM assistant_client_identity WHERE identity_id=? AND identity_type='desktop'",
            )
            .bind(&identity.client_id)
            .fetch_optional(&self.database.pool)
            .await?;
            let allowed = if identity_enabled == Some(true) {
                sqlx::query_scalar::<_, bool>(
                    "SELECT allowed FROM assistant_permissions WHERE identity_id=? AND permission=?",
                )
                .bind(&identity.client_id)
                .bind(permission)
                .fetch_optional(&self.database.pool)
                .await?
                .unwrap_or(false)
            } else {
                false
            };
            sqlx::query("INSERT INTO network_audit(assistant_identity_id,transport,operation,decision,failure_classification) VALUES(?,'desktop',?,?,?)")
                .bind(&identity.client_id)
                .bind(permission)
                .bind(if allowed { "allowed" } else { "denied" })
                .bind(if identity_enabled == Some(true) { None::<&str> } else { Some("assistant_identity_disabled") })
                .execute(&self.database.pool)
                .await?;
            return Ok(allowed);
        }
        let enabled: Option<bool> = sqlx::query_scalar(
            "SELECT enabled FROM mcp_clients WHERE client_id=? AND client_type=?",
        )
        .bind(&identity.client_id)
        .bind(&identity.transport)
        .fetch_optional(&self.database.pool)
        .await?;
        let allowed = if enabled == Some(true) {
            sqlx::query_scalar::<_, bool>(
                "SELECT allowed FROM mcp_client_permissions WHERE client_id=? AND permission=?",
            )
            .bind(&identity.client_id)
            .bind(permission)
            .fetch_optional(&self.database.pool)
            .await?
            .unwrap_or(false)
        } else {
            false
        };
        let known_client: bool =
            sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM mcp_clients WHERE client_id=?)")
                .bind(&identity.client_id)
                .fetch_one(&self.database.pool)
                .await?;
        sqlx::query("INSERT INTO network_audit(client_id,transport,operation,decision,failure_classification) VALUES(?,?,?,?,?)")
            .bind(known_client.then_some(identity.client_id.as_str())).bind(&identity.transport).bind(permission)
            .bind(if allowed { "allowed" } else { "denied" })
            .bind(if enabled == Some(true) { None::<&str> } else if known_client { Some("client_disabled_or_transport_mismatch") } else { Some("unregistered_identity") })
            .execute(&self.database.pool).await?;
        if enabled == Some(true) {
            sqlx::query("UPDATE mcp_clients SET last_connected_at=strftime('%Y-%m-%dT%H:%M:%fZ','now') WHERE client_id=?")
                .bind(&identity.client_id).execute(&self.database.pool).await?;
        }
        Ok(allowed)
    }

    pub async fn authenticate(&self, token: &str) -> Result<Option<ClientIdentity>, AppError> {
        if token.len() > 512 || token.is_empty() {
            return Ok(None);
        }
        let presented = hash_token(token);
        let rows = sqlx::query("SELECT c.client_id,c.client_type,c.enabled,x.token_hash FROM client_credentials x JOIN mcp_clients c ON c.client_id=x.client_id WHERE x.revoked_at IS NULL AND (x.expires_at IS NULL OR x.expires_at > strftime('%Y-%m-%dT%H:%M:%fZ','now'))")
            .fetch_all(&self.database.pool).await?;
        let mut matched: Option<ClientIdentity> = None;
        for row in rows {
            let stored: Vec<u8> = row.try_get("token_hash")?;
            let valid = stored.len() == 32 && bool::from(presented.ct_eq(stored.as_slice()));
            if valid
                && row.try_get::<bool, _>("enabled")?
                && row.try_get::<String, _>("client_type")? == "http"
            {
                matched = Some(ClientIdentity {
                    client_id: row.try_get("client_id")?,
                    transport: "http".into(),
                });
            }
        }
        if let Some(identity) = &matched {
            sqlx::query("UPDATE mcp_clients SET last_connected_at=strftime('%Y-%m-%dT%H:%M:%fZ','now') WHERE client_id=?")
                .bind(&identity.client_id).execute(&self.database.pool).await?;
            sqlx::query("INSERT INTO network_audit(client_id,transport,operation,decision) VALUES(?,'http','http.authenticate','allowed')")
                .bind(&identity.client_id).execute(&self.database.pool).await?;
        } else {
            sqlx::query("INSERT INTO network_audit(transport,operation,decision,failure_classification) VALUES('http','http.authenticate','denied','invalid_credential')")
                .execute(&self.database.pool).await?;
        }
        Ok(matched)
    }

    async fn audit_http_result(
        &self,
        identity: Option<&ClientIdentity>,
        status: u16,
        duration_ms: u128,
    ) -> Result<(), AppError> {
        let decision = if identity.is_none() {
            "denied"
        } else if status >= 500 {
            "failed"
        } else {
            "completed"
        };
        sqlx::query("INSERT INTO network_audit(client_id,transport,operation,decision,http_status,duration_ms,failure_classification) VALUES(?,? ,?, ?,?,?,?)")
            .bind(identity.map(|client| client.client_id.as_str()))
            .bind(identity.map_or("http", |client| client.transport.as_str()))
            .bind(if identity.is_some() { "http.request" } else { "http.authenticate" })
            .bind(decision).bind(i64::from(status)).bind(duration_ms.min(i64::MAX as u128) as i64)
            .bind(if identity.is_none() { Some("unauthorized") } else if status >= 500 { Some("server_error") } else { None })
            .execute(&self.database.pool).await?;
        Ok(())
    }

    pub async fn audit(&self, limit: u32) -> Result<Vec<AuditEvent>, AppError> {
        let rows = sqlx::query("SELECT audit_id,client_id,transport,operation,source_id,league_id,decision,approval_id,http_status,duration_ms,failure_classification,recorded_at FROM network_audit ORDER BY audit_id DESC LIMIT ?")
            .bind(limit.clamp(1, 500)).fetch_all(&self.database.pool).await?;
        rows.into_iter()
            .map(|row| {
                Ok(AuditEvent {
                    audit_id: row.try_get("audit_id")?,
                    client_id: row.try_get("client_id")?,
                    transport: row.try_get("transport")?,
                    operation: row.try_get("operation")?,
                    source_id: row.try_get("source_id")?,
                    league_id: row.try_get("league_id")?,
                    decision: row.try_get("decision")?,
                    approval_id: row.try_get("approval_id")?,
                    http_status: row.try_get("http_status")?,
                    duration_ms: row.try_get("duration_ms")?,
                    failure_classification: row.try_get("failure_classification")?,
                    recorded_at: row.try_get("recorded_at")?,
                })
            })
            .collect()
    }

    pub async fn approvals(&self, limit: u32) -> Result<Vec<Approval>, AppError> {
        sqlx::query("UPDATE network_approvals SET status='expired' WHERE status IN ('pending','approved') AND expires_at <= strftime('%Y-%m-%dT%H:%M:%fZ','now')")
            .execute(&self.database.pool).await?;
        let rows = sqlx::query("SELECT approval_id,client_id,transport,source_id,operation,league_id,category_ids_json,status,requested_at,expires_at FROM network_approvals ORDER BY requested_at DESC LIMIT ?")
            .bind(limit.clamp(1, 500)).fetch_all(&self.database.pool).await?;
        rows.into_iter()
            .map(|row| {
                let encoded: String = row.try_get("category_ids_json")?;
                Ok(Approval {
                    approval_id: row.try_get("approval_id")?,
                    client_id: row.try_get("client_id")?,
                    transport: row.try_get("transport")?,
                    source_id: row.try_get("source_id")?,
                    operation: row.try_get("operation")?,
                    league_id: row.try_get("league_id")?,
                    category_ids: serde_json::from_str(&encoded).unwrap_or_default(),
                    status: row.try_get("status")?,
                    requested_at: row.try_get("requested_at")?,
                    expires_at: row.try_get("expires_at")?,
                })
            })
            .collect()
    }

    pub async fn decide_approval(&self, id: &str, decision: &str) -> Result<(), AppError> {
        if !matches!(decision, "approved" | "rejected" | "cancelled") {
            return Err(AppError::InvalidSetting("invalid approval decision".into()));
        }
        let result = sqlx::query("UPDATE network_approvals SET status=?,decided_at=strftime('%Y-%m-%dT%H:%M:%fZ','now') WHERE approval_id=? AND status='pending' AND expires_at > strftime('%Y-%m-%dT%H:%M:%fZ','now')")
            .bind(decision).bind(id).execute(&self.database.pool).await?;
        if result.rows_affected() == 0 {
            return Err(AppError::InvalidSetting(
                "approval is missing, expired, or already decided".into(),
            ));
        }
        sqlx::query("INSERT INTO network_audit(transport,operation,decision,approval_id) VALUES('desktop','network.approval',?,?)")
            .bind(decision).bind(id).execute(&self.database.pool).await?;
        Ok(())
    }
}

fn delete_os_credential(credential_id: &str) {
    if let Ok(entry) = keyring::Entry::new("THOTH", credential_id) {
        let _ = entry.delete_credential();
    }
}

pub async fn http_auth(
    State(service): State<PermissionService>,
    request: Request<Body>,
    next: Next,
) -> Response {
    let started = std::time::Instant::now();
    let token = request
        .headers()
        .get(header::AUTHORIZATION)
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.strip_prefix("Bearer "));
    let identity = match token {
        Some(token) => service.authenticate(token).await.ok().flatten(),
        None => None,
    };
    let Some(identity) = identity else {
        let _ = service
            .audit_http_result(
                None,
                StatusCode::UNAUTHORIZED.as_u16(),
                started.elapsed().as_millis(),
            )
            .await;
        return StatusCode::UNAUTHORIZED.into_response();
    };
    let mut request = request;
    request.extensions_mut().insert(identity.clone());
    let response = next.run(request).await;
    let _ = service
        .audit_http_result(
            Some(&identity),
            response.status().as_u16(),
            started.elapsed().as_millis(),
        )
        .await;
    response
}

use axum::response::IntoResponse;

pub fn identity_from_context(
    context: &rmcp::service::RequestContext<rmcp::RoleServer>,
    stdio_client_id: Option<&str>,
) -> Option<ClientIdentity> {
    context
        .extensions
        .get::<http::request::Parts>()
        .and_then(|parts| parts.extensions.get::<ClientIdentity>())
        .cloned()
        .or_else(|| {
            stdio_client_id.map(|client_id| ClientIdentity {
                client_id: client_id.to_owned(),
                transport: "stdio".into(),
            })
        })
}

pub fn hash_token(token: &str) -> [u8; 32] {
    Sha256::digest(token.as_bytes()).into()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::Database;

    fn temporary_database_path() -> std::path::PathBuf {
        let unique = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        std::env::temp_dir().join(format!(
            "thoth-permissions-{}-{unique}.sqlite3",
            std::process::id()
        ))
    }

    fn cleanup_database(path: &std::path::Path) {
        let _ = std::fs::remove_file(path);
        let _ = std::fs::remove_file(path.with_extension("sqlite3-wal"));
        let _ = std::fs::remove_file(path.with_extension("sqlite3-shm"));
    }
    #[test]
    fn token_hash_is_fixed_length_and_deterministic() {
        assert_eq!(hash_token("sample-token"), hash_token("sample-token"));
        assert_ne!(hash_token("sample-token"), hash_token("other-token"));
        assert_eq!(hash_token("sample-token").len(), 32);
    }
    #[test]
    fn permissions_are_closed_set() {
        assert!(PERMISSIONS.contains(&"market.read"));
        assert!(!PERMISSIONS.contains(&"watchlists.read"));
    }

    #[tokio::test]
    async fn new_clients_have_no_permissions_and_disabled_clients_are_denied() {
        let path = temporary_database_path();
        let database = Database::connect(&path).await.unwrap();
        let service = PermissionService::new(database.clone());
        let client = service
            .register_client("Test stdio", "stdio")
            .await
            .unwrap();
        let identity = ClientIdentity {
            client_id: client.client_id.clone(),
            transport: "stdio".into(),
        };
        assert!(!service.authorize(&identity, "market.read").await.unwrap());
        service
            .set_permission(&client.client_id, "market.read", true)
            .await
            .unwrap();
        assert!(service.authorize(&identity, "market.read").await.unwrap());
        service
            .set_client_enabled(&client.client_id, false)
            .await
            .unwrap();
        assert!(!service.authorize(&identity, "market.read").await.unwrap());
        drop(service);
        drop(database);
        cleanup_database(&path);
    }

    #[tokio::test]
    async fn system_assistant_has_only_fixed_read_permissions_and_cannot_impersonate() {
        let path = temporary_database_path();
        let database = Database::connect(&path).await.unwrap();
        let service = PermissionService::new(database.clone());
        let desktop = ClientIdentity {
            client_id: "thoth-desktop-assistant".into(),
            transport: "desktop".into(),
        };
        assert!(service.authorize(&desktop, "market.read").await.unwrap());
        assert!(service
            .authorize(&desktop, "market.history.read")
            .await
            .unwrap());
        assert!(service.authorize(&desktop, "watchlist.read").await.unwrap());
        assert!(!service.authorize(&desktop, "market.refresh").await.unwrap());
        assert!(!service
            .authorize(
                &ClientIdentity {
                    client_id: "thoth-desktop-assistant".into(),
                    transport: "http".into()
                },
                "market.read"
            )
            .await
            .unwrap());
        assert!(!service
            .authorize(
                &ClientIdentity {
                    client_id: "other-client".into(),
                    transport: "desktop".into()
                },
                "market.read"
            )
            .await
            .unwrap());
        assert!(service
            .set_permission("thoth-desktop-assistant", "market.refresh", true)
            .await
            .is_err());
        let permissions: Vec<String> =
            sqlx::query_scalar("SELECT permission FROM assistant_permissions ORDER BY permission")
                .fetch_all(&database.pool)
                .await
                .unwrap();
        assert_eq!(
            permissions,
            vec![
                "collection.status.read",
                "market.analytics.read",
                "market.history.read",
                "market.read",
                "sources.read",
                "watchlist.read"
            ]
        );
        drop(service);
        drop(database);
        cleanup_database(&path);
    }

    #[tokio::test]
    async fn ask_approval_is_bound_to_client_request_and_single_use() {
        let path = temporary_database_path();
        let database = Database::connect(&path).await.unwrap();
        let service = PermissionService::new(database.clone());
        let client = service
            .register_client("Test stdio", "stdio")
            .await
            .unwrap();
        let other = service
            .register_client("Other stdio", "stdio")
            .await
            .unwrap();
        service
            .set_permission(&client.client_id, "market.refresh", true)
            .await
            .unwrap();
        service.set_network_mode("ask").await.unwrap();
        let identity = ClientIdentity {
            client_id: client.client_id.clone(),
            transport: "stdio".into(),
        };
        let RefreshDecision::Pending(approval) = service
            .request_refresh(&identity, "Standard", &["currency".into()], None)
            .await
            .unwrap()
        else {
            panic!("expected pending approval");
        };
        service
            .decide_approval(&approval.approval_id, "approved")
            .await
            .unwrap();
        let other_identity = ClientIdentity {
            client_id: other.client_id,
            transport: "stdio".into(),
        };
        assert!(matches!(
            service
                .request_refresh(
                    &other_identity,
                    "Standard",
                    &["currency".into()],
                    Some(&approval.approval_id)
                )
                .await
                .unwrap(),
            RefreshDecision::Denied(_)
        ));
        assert!(matches!(
            service
                .request_refresh(
                    &identity,
                    "Standard",
                    &["unique_weapons".into()],
                    Some(&approval.approval_id)
                )
                .await
                .unwrap(),
            RefreshDecision::Denied(_)
        ));
        assert!(matches!(
            service
                .request_refresh(
                    &identity,
                    "Standard",
                    &["currency".into()],
                    Some(&approval.approval_id)
                )
                .await
                .unwrap(),
            RefreshDecision::Allowed
        ));
        assert!(matches!(
            service
                .request_refresh(
                    &identity,
                    "Standard",
                    &["currency".into()],
                    Some(&approval.approval_id)
                )
                .await
                .unwrap(),
            RefreshDecision::Denied(_)
        ));
        drop(service);
        drop(database);
        cleanup_database(&path);
    }

    #[tokio::test]
    async fn disabled_mode_and_invalid_http_credentials_are_rejected() {
        let path = temporary_database_path();
        let database = Database::connect(&path).await.unwrap();
        let service = PermissionService::new(database.clone());
        let client = service.register_client("Test HTTP", "http").await.unwrap();
        assert!(service
            .authenticate("invalid token")
            .await
            .unwrap()
            .is_none());
        let identity = ClientIdentity {
            client_id: client.client_id,
            transport: "http".into(),
        };
        assert!(matches!(
            service
                .request_refresh(&identity, "Standard", &[], None)
                .await
                .unwrap(),
            RefreshDecision::Denied(_)
        ));
        drop(service);
        drop(database);
        cleanup_database(&path);
    }

    #[tokio::test]
    async fn ask_mode_accepts_explicit_source_grants_and_enforces_refresh_rate_limit() {
        let path = temporary_database_path();
        let database = Database::connect(&path).await.unwrap();
        let service = PermissionService::new(database.clone());
        let client = service
            .register_client("Granted stdio", "stdio")
            .await
            .unwrap();
        service.set_network_mode("ask").await.unwrap();
        service
            .set_source_grant(&client.client_id, true)
            .await
            .unwrap();
        let identity = ClientIdentity {
            client_id: client.client_id,
            transport: "stdio".into(),
        };
        assert!(matches!(
            service
                .request_refresh(&identity, "Standard", &[], None)
                .await
                .unwrap(),
            RefreshDecision::Allowed
        ));
        service
            .complete_refresh(&identity, "Standard", &[], 1, true)
            .await
            .unwrap();
        assert!(matches!(
            service
                .request_refresh(&identity, "Standard", &[], None)
                .await
                .unwrap(),
            RefreshDecision::Denied(_)
        ));
        drop(service);
        drop(database);
        cleanup_database(&path);
    }

    #[tokio::test]
    async fn expired_approval_cannot_be_consumed_and_is_marked_expired() {
        let path = temporary_database_path();
        let database = Database::connect(&path).await.unwrap();
        let service = PermissionService::new(database.clone());
        let client = service
            .register_client("Test stdio", "stdio")
            .await
            .unwrap();
        service.set_network_mode("ask").await.unwrap();
        let identity = ClientIdentity {
            client_id: client.client_id,
            transport: "stdio".into(),
        };
        let RefreshDecision::Pending(approval) = service
            .request_refresh(&identity, "Standard", &[], None)
            .await
            .unwrap()
        else {
            panic!("expected pending approval");
        };
        sqlx::query(
            "UPDATE network_approvals SET expires_at='2000-01-01T00:00:00Z' WHERE approval_id=?",
        )
        .bind(&approval.approval_id)
        .execute(&database.pool)
        .await
        .unwrap();
        assert!(matches!(
            service
                .request_refresh(&identity, "Standard", &[], Some(&approval.approval_id))
                .await
                .unwrap(),
            RefreshDecision::Denied(_)
        ));
        assert_eq!(service.approvals(10).await.unwrap()[0].status, "expired");
        drop(service);
        drop(database);
        cleanup_database(&path);
    }

    #[tokio::test]
    async fn valid_revoked_and_expired_http_tokens_are_rejected_appropriately() {
        let path = temporary_database_path();
        let database = Database::connect(&path).await.unwrap();
        let service = PermissionService::new(database.clone());
        let client = service.register_client("Test HTTP", "http").await.unwrap();
        let token = "registered-test-token";
        let hash = hash_token(token);
        sqlx::query("INSERT INTO client_credentials(credential_id,client_id,token_hash) VALUES('active-test-token',?,?)")
            .bind(&client.client_id).bind(hash.as_slice()).execute(&database.pool).await.unwrap();
        assert_eq!(
            service
                .authenticate(token)
                .await
                .unwrap()
                .unwrap()
                .client_id,
            client.client_id
        );
        sqlx::query("UPDATE client_credentials SET revoked_at=strftime('%Y-%m-%dT%H:%M:%fZ','now') WHERE credential_id='active-test-token'")
            .execute(&database.pool).await.unwrap();
        assert!(service.authenticate(token).await.unwrap().is_none());
        let expired_hash = hash_token("expired-test-token");
        sqlx::query("INSERT INTO client_credentials(credential_id,client_id,token_hash,expires_at) VALUES('expired-test-token',?,?, '2000-01-01T00:00:00Z')")
            .bind(&client.client_id).bind(expired_hash.as_slice()).execute(&database.pool).await.unwrap();
        assert!(service
            .authenticate("expired-test-token")
            .await
            .unwrap()
            .is_none());
        drop(service);
        drop(database);
        cleanup_database(&path);
    }
}
