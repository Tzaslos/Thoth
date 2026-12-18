use serde::Serialize;
use serde_json::{json, Value};
use sqlx::Row;
use uuid::Uuid;

use crate::{db::Database, error::AppError};

use super::service::{AssistantMessage, Conversation};

pub(super) async fn list(
    database: &Database,
    retention_days: u32,
) -> Result<Vec<Conversation>, AppError> {
    sqlx::query("DELETE FROM assistant_conversations WHERE updated_at < strftime('%Y-%m-%dT%H:%M:%fZ','now',?)")
        .bind(format!("-{retention_days} days"))
        .execute(&database.pool)
        .await?;
    let rows = sqlx::query("SELECT c.conversation_id,c.title,c.model_id,c.created_at,c.updated_at,COUNT(m.message_id) message_count FROM assistant_conversations c LEFT JOIN assistant_messages m ON m.conversation_id=c.conversation_id GROUP BY c.conversation_id ORDER BY c.updated_at DESC LIMIT 200")
        .fetch_all(&database.pool).await?;
    rows.into_iter()
        .map(|row| {
            Ok(Conversation {
                conversation_id: row.try_get("conversation_id")?,
                title: row.try_get("title")?,
                model_id: row.try_get("model_id")?,
                created_at: row.try_get("created_at")?,
                updated_at: row.try_get("updated_at")?,
                message_count: row.try_get("message_count")?,
            })
        })
        .collect()
}

pub(super) async fn create(database: &Database, id: &str) -> Result<(), AppError> {
    sqlx::query(
        "INSERT INTO assistant_conversations(conversation_id,title) VALUES(?, 'New conversation')",
    )
    .bind(id)
    .execute(&database.pool)
    .await?;
    Ok(())
}

pub(super) async fn rename(database: &Database, id: &str, title: &str) -> Result<(), AppError> {
    let title = title.trim();
    if title.is_empty() || title.len() > 160 || title.contains('\0') {
        return Err(AppError::InvalidSetting(
            "conversation title must contain 1 to 160 characters".into(),
        ));
    }
    let result = sqlx::query("UPDATE assistant_conversations SET title=?,updated_at=strftime('%Y-%m-%dT%H:%M:%fZ','now') WHERE conversation_id=?")
        .bind(title).bind(id).execute(&database.pool).await?;
    if result.rows_affected() == 0 {
        return Err(AppError::InvalidSetting(
            "unknown assistant conversation".into(),
        ));
    }
    Ok(())
}

pub(super) async fn delete(database: &Database, id: &str) -> Result<(), AppError> {
    sqlx::query("DELETE FROM assistant_conversations WHERE conversation_id=?")
        .bind(id)
        .execute(&database.pool)
        .await?;
    Ok(())
}

pub(super) async fn clear(database: &Database) -> Result<(), AppError> {
    sqlx::query("DELETE FROM assistant_conversations")
        .execute(&database.pool)
        .await?;
    Ok(())
}

pub(super) async fn messages(
    database: &Database,
    id: &str,
) -> Result<Vec<AssistantMessage>, AppError> {
    let rows = sqlx::query("SELECT message_id,conversation_id,role,content,model_id,tool_name,tool_call_id,tool_calls_json,tool_data_json,created_at FROM assistant_messages WHERE conversation_id=? ORDER BY created_at,message_id")
        .bind(id).fetch_all(&database.pool).await?;
    rows.into_iter()
        .map(|row| {
            Ok(AssistantMessage {
                message_id: row.try_get("message_id")?,
                conversation_id: row.try_get("conversation_id")?,
                role: row.try_get("role")?,
                content: row.try_get("content")?,
                model_id: row.try_get("model_id")?,
                tool_name: row.try_get("tool_name")?,
                tool_call_id: row.try_get("tool_call_id")?,
                tool_calls_json: row.try_get("tool_calls_json")?,
                tool_data_json: row.try_get("tool_data_json")?,
                created_at: row.try_get("created_at")?,
            })
        })
        .collect()
}

pub(super) async fn add_message(
    database: &Database,
    conversation_id: &str,
    role: &str,
    content: &str,
    model_id: Option<&str>,
    tool_name: Option<&str>,
    tool_call_id: Option<&str>,
    tool_calls: Option<&Value>,
    tool_data: Option<&Value>,
) -> Result<AssistantMessage, AppError> {
    if !matches!(role, "user" | "assistant" | "tool") || content.len() > 100_000 {
        return Err(AppError::InvalidSetting("invalid assistant message".into()));
    }
    let message_id = Uuid::new_v4().to_string();
    let calls = tool_calls.map(Value::to_string);
    let data = tool_data.map(Value::to_string);
    let row = sqlx::query("INSERT INTO assistant_messages(message_id,conversation_id,role,content,model_id,tool_name,tool_call_id,tool_calls_json,tool_data_json) VALUES(?,?,?,?,?,?,?,?,?) RETURNING message_id,conversation_id,role,content,model_id,tool_name,tool_call_id,tool_calls_json,tool_data_json,created_at")
        .bind(&message_id).bind(conversation_id).bind(role).bind(content).bind(model_id).bind(tool_name).bind(tool_call_id).bind(calls).bind(data)
        .fetch_one(&database.pool).await?;
    sqlx::query("UPDATE assistant_conversations SET model_id=COALESCE(?,model_id),updated_at=strftime('%Y-%m-%dT%H:%M:%fZ','now'),title=CASE WHEN title='New conversation' AND ?='user' THEN substr(?,1,157) ELSE title END WHERE conversation_id=?")
        .bind(model_id).bind(role).bind(content).bind(conversation_id).execute(&database.pool).await?;
    Ok(AssistantMessage {
        message_id: row.try_get("message_id")?,
        conversation_id: row.try_get("conversation_id")?,
        role: row.try_get("role")?,
        content: row.try_get("content")?,
        model_id: row.try_get("model_id")?,
        tool_name: row.try_get("tool_name")?,
        tool_call_id: row.try_get("tool_call_id")?,
        tool_calls_json: row.try_get("tool_calls_json")?,
        tool_data_json: row.try_get("tool_data_json")?,
        created_at: row.try_get("created_at")?,
    })
}

pub(super) fn to_openai_value(message: &AssistantMessage) -> Value {
    match message.role.as_str() {
        "tool" => {
            json!({"role":"tool","tool_call_id":message.tool_call_id,"content":message.content})
        }
        "assistant" => {
            let mut value = json!({"role":"assistant","content":message.content});
            if let Some(calls) = message
                .tool_calls_json
                .as_deref()
                .and_then(|raw| serde_json::from_str::<Value>(raw).ok())
            {
                value["tool_calls"] = calls;
            }
            value
        }
        _ => json!({"role":"user","content":message.content}),
    }
}

#[allow(dead_code)]
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct ConversationExport<'a> {
    pub conversation: &'a Conversation,
    pub messages: &'a [AssistantMessage],
}
