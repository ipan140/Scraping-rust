use crate::api::AppState;
use crate::auth::model::Claims;
use crate::browser;
use crate::config::model::{CategoryConfig, ScraperConfig, WebDriverConfig};
use crate::scenario::model::{CreateScenarioRequest, Scenario, ScrapeRun};
use crate::scenario::repository;
use crate::scraper;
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
    path = "/api/v1/scenarios",
    security(("bearer_auth" = [])),
    responses((status = 200, description = "List user scenarios", body = [Scenario])),
    tag = "Scenarios"
)]
pub async fn list_scenarios(
    State(state): State<AppState>,
    Extension(claims): Extension<Claims>,
) -> Result<Json<Vec<Scenario>>, (StatusCode, Json<Value>)> {
    repository::list_scenarios(&state.db, &claims.sub)
        .await
        .map(Json)
        .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, Json(json!({ "error": e.to_string() }))))
}

#[utoipa::path(
    post,
    path = "/api/v1/scenarios",
    security(("bearer_auth" = [])),
    request_body = CreateScenarioRequest,
    responses((status = 201, description = "Scenario created", body = Scenario)),
    tag = "Scenarios"
)]
pub async fn create_scenario(
    State(state): State<AppState>,
    Extension(claims): Extension<Claims>,
    Json(payload): Json<CreateScenarioRequest>,
) -> Result<(StatusCode, Json<Scenario>), (StatusCode, Json<Value>)> {
    let scenario = Scenario {
        id: Uuid::new_v4().to_string(),
        user_id: claims.sub,
        name: payload.name,
        start_url: payload.start_url,
        config_json: payload.config_json,
        created_at: Utc::now().to_rfc3339(),
    };

    repository::create_scenario(&state.db, &scenario)
        .await
        .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, Json(json!({ "error": e.to_string() }))))?;

    Ok((StatusCode::CREATED, Json(scenario)))
}

#[utoipa::path(
    delete,
    path = "/api/v1/scenarios/{id}",
    security(("bearer_auth" = [])),
    params(("id" = String, Path, description = "Scenario ID")),
    responses((status = 204, description = "Scenario deleted"), (status = 404, description = "Not found")),
    tag = "Scenarios"
)]
pub async fn delete_scenario(
    State(state): State<AppState>,
    Extension(claims): Extension<Claims>,
    Path(id): Path<String>,
) -> Result<StatusCode, (StatusCode, Json<Value>)> {
    let affected = repository::delete_scenario(&state.db, &id, &claims.sub)
        .await
        .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, Json(json!({ "error": e.to_string() }))))?;

    if affected == 0 {
        return Err((StatusCode::NOT_FOUND, Json(json!({ "error": "Scenario not found" }))));
    }
    Ok(StatusCode::NO_CONTENT)
}

#[utoipa::path(
    post,
    path = "/api/v1/scenarios/{id}/run",
    security(("bearer_auth" = [])),
    params(("id" = String, Path, description = "Scenario ID")),
    responses((status = 202, description = "Scrape run started", body = ScrapeRun), (status = 404, description = "Not found")),
    tag = "Scenarios"
)]
pub async fn run_scenario(
    State(state): State<AppState>,
    Extension(claims): Extension<Claims>,
    Path(id): Path<String>,
) -> Result<(StatusCode, Json<ScrapeRun>), (StatusCode, Json<Value>)> {
    let scenario = repository::find_scenario(&state.db, &id, &claims.sub)
        .await
        .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, Json(json!({ "error": e.to_string() }))))?
        .ok_or((StatusCode::NOT_FOUND, Json(json!({ "error": "Scenario not found" }))))?;

    let category_cfg: CategoryConfig = serde_json::from_str(&scenario.config_json)
        .map_err(|e| (StatusCode::BAD_REQUEST, Json(json!({ "error": format!("Invalid config_json: {}", e) }))))?;

    let run = ScrapeRun {
        id: Uuid::new_v4().to_string(),
        scenario_id: scenario.id.clone(),
        user_id: claims.sub,
        status: "running".to_string(),
        total_items: 0,
        result_json: None,
        error_message: None,
        started_at: Utc::now().to_rfc3339(),
        finished_at: None,
    };

    repository::create_run(&state.db, &run)
        .await
        .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, Json(json!({ "error": e.to_string() }))))?;

    let db = state.db.clone();
    let run_id = run.id.clone();

    tokio::spawn(async move {
        let wd_url = std::env::var("WEBDRIVER_URL").unwrap_or_else(|_| "http://localhost:9515".to_string());
        let headless = std::env::var("HEADLESS")
            .ok()
            .and_then(|v| v.parse::<bool>().ok())
            .unwrap_or(true);

        let wd_cfg = WebDriverConfig {
            url: wd_url,
            driver_path: None,
            browser: "chrome".to_string(),
            headless,
            page_load_timeout_secs: 30,
            implicit_wait_secs: 5,
        };
        let scraper_cfg = ScraperConfig {
            default_delay_ms: 1500,
            max_retries: 2,
            screenshot_on_error: true,
            screenshot_dir: "artifacts/screenshots".to_string(),
            output_dir: "output".to_string(),
        };

        match browser::driver::init_driver(&wd_cfg).await {
            Ok(driver) => {
                let items = scraper::engine::run_scraper(&driver, &[category_cfg], &scraper_cfg, None).await;
                browser::driver::close_driver(driver).await;
                let total = items.len() as i32;
                let json_str = serde_json::to_string(&items).unwrap_or_else(|_| "[]".to_string());
                let _ = repository::update_run_completed(&db, &run_id, total, &json_str, &Utc::now().to_rfc3339()).await;
            }
            Err(e) => {
                let _ = repository::update_run_failed(&db, &run_id, &e.to_string(), &Utc::now().to_rfc3339()).await;
            }
        }
    });

    Ok((StatusCode::ACCEPTED, Json(run)))
}

#[utoipa::path(
    get,
    path = "/api/v1/scenarios/runs/{run_id}",
    security(("bearer_auth" = [])),
    params(("run_id" = String, Path, description = "Run ID")),
    responses((status = 200, description = "Scrape run details", body = ScrapeRun), (status = 404, description = "Not found")),
    tag = "Scenarios"
)]
pub async fn get_run(
    State(state): State<AppState>,
    Extension(claims): Extension<Claims>,
    Path(run_id): Path<String>,
) -> Result<Json<ScrapeRun>, (StatusCode, Json<Value>)> {
    repository::find_run(&state.db, &run_id, &claims.sub)
        .await
        .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, Json(json!({ "error": e.to_string() }))))?
        .map(Json)
        .ok_or((StatusCode::NOT_FOUND, Json(json!({ "error": "Run not found" }))))
}
