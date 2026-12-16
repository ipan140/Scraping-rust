use crate::api::AppState;
use crate::auth::model::Claims;
use crate::notification::model::NotificationListResponse;
use crate::notification::repository;
use axum::{
    extract::{Extension, Path, State},
    http::StatusCode,
    Json,
};
use serde_json::{json, Value};

#[utoipa::path(
    get,
    path = "/api/v1/notifications",
    security(("bearer_auth" = [])),
    responses((status = 200, description = "List user notifications", body = NotificationListResponse)),
    tag = "Notifications"
)]
pub async fn list_notifications(
    State(state): State<AppState>,
    Extension(claims): Extension<Claims>,
) -> Result<Json<NotificationListResponse>, (StatusCode, Json<Value>)> {
    let items = repository::list_notifications(&state.db, &claims.sub)
        .await
        .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, Json(json!({ "error": e.to_string() }))))?;
    let unread_count = repository::count_unread(&state.db, &claims.sub)
        .await
        .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, Json(json!({ "error": e.to_string() }))))?;

    Ok(Json(NotificationListResponse {
        unread_count,
        items,
    }))
}

#[utoipa::path(
    patch,
    path = "/api/v1/notifications/{id}/read",
    security(("bearer_auth" = [])),
    params(("id" = String, Path, description = "Notification ID")),
    responses((status = 204, description = "Marked as read"), (status = 404, description = "Not found")),
    tag = "Notifications"
)]
pub async fn mark_read(
    State(state): State<AppState>,
    Extension(claims): Extension<Claims>,
    Path(id): Path<String>,
) -> Result<StatusCode, (StatusCode, Json<Value>)> {
    let affected = repository::mark_read(&state.db, &id, &claims.sub)
        .await
        .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, Json(json!({ "error": e.to_string() }))))?;

    if affected == 0 {
        return Err((
            StatusCode::NOT_FOUND,
            Json(json!({ "error": "Notification not found" })),
        ));
    }
    Ok(StatusCode::NO_CONTENT)
}

#[utoipa::path(
    patch,
    path = "/api/v1/notifications/read-all",
    security(("bearer_auth" = [])),
    responses((status = 204, description = "All notifications marked as read")),
    tag = "Notifications"
)]
pub async fn mark_all_read(
    State(state): State<AppState>,
    Extension(claims): Extension<Claims>,
) -> Result<StatusCode, (StatusCode, Json<Value>)> {
    repository::mark_all_read(&state.db, &claims.sub)
        .await
        .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, Json(json!({ "error": e.to_string() }))))?;
    Ok(StatusCode::NO_CONTENT)
}
