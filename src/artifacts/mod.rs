use axum::{
    extract::Path,
    http::{header, StatusCode},
    response::IntoResponse,
    Json,
};
use serde_json::{json, Value};
use std::path::PathBuf;

#[utoipa::path(
    get,
    path = "/api/v1/artifacts/screenshots/{filename}",
    security(("bearer_auth" = [])),
    params(("filename" = String, Path, description = "Screenshot filename (e.g. electronics_20261216_120000.png)")),
    responses(
        (status = 200, description = "PNG image"),
        (status = 400, description = "Invalid filename"),
        (status = 404, description = "Screenshot not found")
    ),
    tag = "Artifacts"
)]
pub async fn get_screenshot(
    Path(filename): Path<String>,
) -> Result<impl IntoResponse, (StatusCode, Json<Value>)> {
    if filename.contains("..") || filename.contains('/') || filename.contains('\\') {
        return Err((
            StatusCode::BAD_REQUEST,
            Json(json!({ "error": "Invalid filename" })),
        ));
    }

    let path = PathBuf::from("artifacts/screenshots").join(&filename);
    let bytes = tokio::fs::read(&path).await.map_err(|_| {
        (
            StatusCode::NOT_FOUND,
            Json(json!({ "error": "Screenshot not found" })),
        )
    })?;

    Ok(([(header::CONTENT_TYPE, "image/png")], bytes))
}
