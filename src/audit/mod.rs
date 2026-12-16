use crate::api::AppState;
use crate::auth::model::Claims;
use axum::{
    extract::{Extension, State},
    http::StatusCode,
    Json,
};
use chrono::Utc;
use serde::Serialize;
use serde_json::{json, Value};
use sqlx::{FromRow, PgPool};
use utoipa::ToSchema;
use uuid::Uuid;

#[derive(Debug, Clone, FromRow, Serialize, ToSchema)]
pub struct AuditLog {
    pub id: String,
    pub user_id: String,
    pub action: String,
    pub target_id: Option<String>,
    pub details: Option<String>,
    pub created_at: String,
}

pub async fn log_audit(
    pool: &PgPool,
    user_id: &str,
    action: &str,
    target_id: Option<&str>,
    details: Option<&str>,
) {
    let _ = sqlx::query(
        "INSERT INTO audit_logs (id, user_id, action, target_id, details, created_at) VALUES ($1, $2, $3, $4, $5, $6)",
    )
    .bind(Uuid::new_v4().to_string())
    .bind(user_id)
    .bind(action)
    .bind(target_id)
    .bind(details)
    .bind(Utc::now().to_rfc3339())
    .execute(pool)
    .await;
}

#[utoipa::path(
    get,
    path = "/api/v1/audit-logs",
    security(("bearer_auth" = [])),
    responses((status = 200, description = "List user audit logs", body = [AuditLog])),
    tag = "Audit"
)]
pub async fn list_audit_logs(
    State(state): State<AppState>,
    Extension(claims): Extension<Claims>,
) -> Result<Json<Vec<AuditLog>>, (StatusCode, Json<Value>)> {
    sqlx::query_as::<_, AuditLog>(
        "SELECT id, user_id, action, target_id, details, created_at FROM audit_logs WHERE user_id = $1 ORDER BY created_at DESC LIMIT 100",
    )
    .bind(&claims.sub)
    .fetch_all(&state.db)
    .await
    .map(Json)
    .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, Json(json!({ "error": e.to_string() }))))
}
