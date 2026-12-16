use crate::api::AppState;
use crate::auth::model::Claims;
use crate::webhook::model::{CreateWebhookRequest, UpdateWebhookRequest, Webhook};
use crate::webhook::repository;
use axum::{
    extract::{Extension, Path, State},
    http::StatusCode,
    Json,
};
use chrono::Utc;
use serde_json::{json, Value};
use uuid::Uuid;

#[utoipa::path(
    get,
    path = "/api/v1/webhooks",
    security(("bearer_auth" = [])),
    responses((status = 200, description = "List webhooks", body = [Webhook])),
    tag = "Webhooks"
)]
pub async fn list_webhooks(
    State(state): State<AppState>,
    Extension(claims): Extension<Claims>,
) -> Result<Json<Vec<Webhook>>, (StatusCode, Json<Value>)> {
    repository::list_webhooks(&state.db, &claims.sub)
        .await
        .map(Json)
        .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, Json(json!({ "error": e.to_string() }))))
}

#[utoipa::path(
    post,
    path = "/api/v1/webhooks",
    security(("bearer_auth" = [])),
    request_body = CreateWebhookRequest,
    responses((status = 201, description = "Webhook created", body = Webhook)),
    tag = "Webhooks"
)]
pub async fn create_webhook(
    State(state): State<AppState>,
    Extension(claims): Extension<Claims>,
    Json(payload): Json<CreateWebhookRequest>,
) -> Result<(StatusCode, Json<Webhook>), (StatusCode, Json<Value>)> {
    let wh = Webhook {
        id: Uuid::new_v4().to_string(),
        user_id: claims.sub,
        name: payload.name,
        url: payload.url,
        enabled: true,
        created_at: Utc::now().to_rfc3339(),
    };

    repository::create_webhook(&state.db, &wh)
        .await
        .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, Json(json!({ "error": e.to_string() }))))?;

    Ok((StatusCode::CREATED, Json(wh)))
}

#[utoipa::path(
    delete,
    path = "/api/v1/webhooks/{id}",
    security(("bearer_auth" = [])),
    params(("id" = String, Path, description = "Webhook ID")),
    responses((status = 204, description = "Webhook deleted"), (status = 404, description = "Not found")),
    tag = "Webhooks"
)]
pub async fn delete_webhook(
    State(state): State<AppState>,
    Extension(claims): Extension<Claims>,
    Path(id): Path<String>,
) -> Result<StatusCode, (StatusCode, Json<Value>)> {
    let affected = repository::delete_webhook(&state.db, &id, &claims.sub)
        .await
        .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, Json(json!({ "error": e.to_string() }))))?;

    if affected == 0 {
        return Err((StatusCode::NOT_FOUND, Json(json!({ "error": "Webhook not found" }))));
    }
    Ok(StatusCode::NO_CONTENT)
}

#[utoipa::path(
    patch,
    path = "/api/v1/webhooks/{id}/toggle",
    security(("bearer_auth" = [])),
    params(("id" = String, Path, description = "Webhook ID")),
    responses((status = 200, description = "Webhook toggled", body = Webhook), (status = 404, description = "Not found")),
    tag = "Webhooks"
)]
pub async fn toggle_webhook(
    State(state): State<AppState>,
    Extension(claims): Extension<Claims>,
    Path(id): Path<String>,
) -> Result<Json<Webhook>, (StatusCode, Json<Value>)> {
    repository::toggle_webhook(&state.db, &id, &claims.sub)
        .await
        .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, Json(json!({ "error": e.to_string() }))))?
        .map(Json)
        .ok_or((StatusCode::NOT_FOUND, Json(json!({ "error": "Webhook not found" }))))
}

#[utoipa::path(
    put,
    path = "/api/v1/webhooks/{id}",
    security(("bearer_auth" = [])),
    params(("id" = String, Path, description = "Webhook ID")),
    request_body = UpdateWebhookRequest,
    responses((status = 200, description = "Webhook updated", body = Webhook), (status = 404, description = "Not found")),
    tag = "Webhooks"
)]
pub async fn update_webhook(
    State(state): State<AppState>,
    Extension(claims): Extension<Claims>,
    Path(id): Path<String>,
    Json(payload): Json<UpdateWebhookRequest>,
) -> Result<Json<Webhook>, (StatusCode, Json<Value>)> {
    repository::update_webhook(
        &state.db,
        &id,
        &claims.sub,
        payload.name.as_deref(),
        payload.url.as_deref(),
    )
    .await
    .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, Json(json!({ "error": e.to_string() }))))?
    .map(Json)
    .ok_or((StatusCode::NOT_FOUND, Json(json!({ "error": "Webhook not found" }))))
}
