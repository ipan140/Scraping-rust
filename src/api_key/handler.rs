use crate::api::AppState;
use crate::api_key::model::{ApiKey, CreateApiKeyRequest};
use crate::api_key::repository;
use crate::auth::model::Claims;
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
    path = "/api/v1/api-keys",
    security(("bearer_auth" = [])),
    responses((status = 200, description = "List API keys", body = [ApiKey])),
    tag = "API Keys"
)]
pub async fn list_api_keys(
    State(state): State<AppState>,
    Extension(claims): Extension<Claims>,
) -> Result<Json<Vec<ApiKey>>, (StatusCode, Json<Value>)> {
    repository::list_api_keys(&state.db, &claims.sub)
        .await
        .map(Json)
        .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, Json(json!({ "error": e.to_string() }))))
}

#[utoipa::path(
    post,
    path = "/api/v1/api-keys",
    security(("bearer_auth" = [])),
    request_body = CreateApiKeyRequest,
    responses((status = 201, description = "API key created", body = ApiKey)),
    tag = "API Keys"
)]
pub async fn create_api_key(
    State(state): State<AppState>,
    Extension(claims): Extension<Claims>,
    Json(payload): Json<CreateApiKeyRequest>,
) -> Result<(StatusCode, Json<ApiKey>), (StatusCode, Json<Value>)> {
    let key = ApiKey {
        id: Uuid::new_v4().to_string(),
        user_id: claims.sub,
        name: payload.name,
        key_value: format!("sk_{}", Uuid::new_v4().to_string().replace('-', "")),
        created_at: Utc::now().to_rfc3339(),
    };

    repository::create_api_key(&state.db, &key)
        .await
        .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, Json(json!({ "error": e.to_string() }))))?;

    Ok((StatusCode::CREATED, Json(key)))
}

#[utoipa::path(
    delete,
    path = "/api/v1/api-keys/{id}",
    security(("bearer_auth" = [])),
    params(("id" = String, Path, description = "API Key ID")),
    responses((status = 204, description = "API key deleted"), (status = 404, description = "Not found")),
    tag = "API Keys"
)]
pub async fn delete_api_key(
    State(state): State<AppState>,
    Extension(claims): Extension<Claims>,
    Path(id): Path<String>,
) -> Result<StatusCode, (StatusCode, Json<Value>)> {
    let affected = repository::delete_api_key(&state.db, &id, &claims.sub)
        .await
        .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, Json(json!({ "error": e.to_string() }))))?;

    if affected == 0 {
        return Err((StatusCode::NOT_FOUND, Json(json!({ "error": "API key not found" }))));
    }
    Ok(StatusCode::NO_CONTENT)
}
