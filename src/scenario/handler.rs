use crate::api::AppState;
use crate::auth::model::Claims;
use crate::browser;
use crate::config::model::{CategoryConfig, ScraperConfig, WebDriverConfig};
use crate::model::ScrapedItem;
use crate::scenario::model::{
    CreateScenarioRequest, DashboardStats, ExportQuery, ItemListQuery, PreviewRequest,
    RunListQuery, Scenario, ScrapeRun, ScrapedItemRow, UpdateScenarioRequest,
};
use crate::scenario::repository;
use crate::scraper;
use axum::{
    extract::{Extension, Path, Query, State},
    http::{header, StatusCode},
    response::IntoResponse,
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
        app_type: payload.app_type.unwrap_or_else(|| "general".to_string()),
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
    let sem = state.driver_semaphore.clone();
    let run_id = run.id.clone();
    let scenario_id = scenario.id.clone();
    let user_id = run.user_id.clone();
    let app_type = scenario.app_type.clone();

    tokio::spawn(async move {
        let _permit = sem.acquire_owned().await;
        let wd_url = std::env::var("WEBDRIVER_URL").unwrap_or_else(|_| "http://localhost:9515".to_string());
        let headless = std::env::var("HEADLESS")
            .ok()
            .and_then(|v| v.parse::<bool>().ok())
            .unwrap_or(true);

        let wd_cfg = WebDriverConfig {
            url: wd_url,
            driver_path: None,
            proxy_url: None,
            user_agent: None,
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
                let _ = repository::insert_scraped_items(&db, &run_id, &scenario_id, &user_id, &app_type, &items).await;
                let _ = repository::update_run_completed(&db, &run_id, total, &json_str, &Utc::now().to_rfc3339()).await;
                let _ = crate::notification::repository::create_notification(
                    &db,
                    &user_id,
                    "Scraping Selesai",
                    &format!("Scenario '{}' selesai: {} item ditemukan.", scenario.name, total),
                )
                .await;
            }
            Err(e) => {
                let err_msg = e.to_string();
                let _ = repository::update_run_failed(&db, &run_id, &err_msg, &Utc::now().to_rfc3339()).await;
                let _ = crate::notification::repository::create_notification(
                    &db,
                    &user_id,
                    "Scraping Gagal",
                    &format!("Scenario '{}' gagal: {}", scenario.name, err_msg),
                )
                .await;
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

#[utoipa::path(
    put,
    path = "/api/v1/scenarios/{id}",
    security(("bearer_auth" = [])),
    params(("id" = String, Path, description = "Scenario ID")),
    request_body = UpdateScenarioRequest,
    responses((status = 200, description = "Scenario updated", body = Scenario), (status = 404, description = "Not found")),
    tag = "Scenarios"
)]
pub async fn update_scenario(
    State(state): State<AppState>,
    Extension(claims): Extension<Claims>,
    Path(id): Path<String>,
    Json(payload): Json<UpdateScenarioRequest>,
) -> Result<Json<Scenario>, (StatusCode, Json<Value>)> {
    let mut scenario = repository::find_scenario(&state.db, &id, &claims.sub)
        .await
        .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, Json(json!({ "error": e.to_string() }))))?
        .ok_or((StatusCode::NOT_FOUND, Json(json!({ "error": "Scenario not found" }))))?;

    if let Some(name) = payload.name {
        scenario.name = name;
    }
    if let Some(app_type) = payload.app_type {
        scenario.app_type = app_type;
    }
    if let Some(start_url) = payload.start_url {
        scenario.start_url = start_url;
    }
    if let Some(config_json) = payload.config_json {
        scenario.config_json = config_json;
    }

    repository::update_scenario(
        &state.db,
        &scenario.id,
        &claims.sub,
        &scenario.name,
        &scenario.app_type,
        &scenario.start_url,
        &scenario.config_json,
    )
    .await
    .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, Json(json!({ "error": e.to_string() }))))?;

    Ok(Json(scenario))
}

#[utoipa::path(
    get,
    path = "/api/v1/scenarios/runs",
    security(("bearer_auth" = [])),
    params(
        ("status" = Option<String>, Query, description = "Filter by status (running, completed, failed)"),
        ("page" = Option<i64>, Query, description = "Page number (default 1)"),
        ("per_page" = Option<i64>, Query, description = "Items per page (default 20)")
    ),
    responses((status = 200, description = "List scrape runs", body = [ScrapeRun])),
    tag = "Scenarios"
)]
pub async fn list_runs(
    State(state): State<AppState>,
    Extension(claims): Extension<Claims>,
    Query(query): Query<RunListQuery>,
) -> Result<Json<Vec<ScrapeRun>>, (StatusCode, Json<Value>)> {
    let page = query.page.unwrap_or(1).max(1);
    let per_page = query.per_page.unwrap_or(20).clamp(1, 100);
    let offset = (page - 1) * per_page;

    repository::list_runs(&state.db, &claims.sub, query.status.as_deref(), per_page, offset)
        .await
        .map(Json)
        .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, Json(json!({ "error": e.to_string() }))))
}

#[utoipa::path(
    get,
    path = "/api/v1/scenarios/runs/{run_id}/export",
    security(("bearer_auth" = [])),
    params(
        ("run_id" = String, Path, description = "Run ID"),
        ("format" = Option<String>, Query, description = "Export format: json, csv, or xlsx (default json)")
    ),
    responses((status = 200, description = "Exported file"), (status = 404, description = "Not found")),
    tag = "Scenarios"
)]
pub async fn export_run(
    State(state): State<AppState>,
    Extension(claims): Extension<Claims>,
    Path(run_id): Path<String>,
    Query(query): Query<ExportQuery>,
) -> Result<impl IntoResponse, (StatusCode, Json<Value>)> {
    let run = repository::find_run(&state.db, &run_id, &claims.sub)
        .await
        .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, Json(json!({ "error": e.to_string() }))))?
        .ok_or((StatusCode::NOT_FOUND, Json(json!({ "error": "Run not found" }))))?;

    let raw_json = run.result_json.unwrap_or_else(|| "[]".to_string());
    let fmt = query.format.unwrap_or_else(|| "json".to_string()).to_lowercase();

    if fmt == "xlsx" {
        let items: Vec<ScrapedItem> = serde_json::from_str(&raw_json).unwrap_or_default();
        let mut workbook = rust_xlsxwriter::Workbook::new();
        let sheet = workbook.add_worksheet();

        let _ = sheet.write_string(0, 0, "category");
        let _ = sheet.write_string(0, 1, "title");
        let _ = sheet.write_string(0, 2, "price");
        let _ = sheet.write_string(0, 3, "url");
        let _ = sheet.write_string(0, 4, "scraped_at");

        for (idx, item) in items.iter().enumerate() {
            let row = (idx + 1) as u32;
            let _ = sheet.write_string(row, 0, &item.category);
            let _ = sheet.write_string(row, 1, &item.title);
            let _ = sheet.write_string(row, 2, item.price.as_deref().unwrap_or(""));
            let _ = sheet.write_string(row, 3, item.url.as_deref().unwrap_or(""));
            let _ = sheet.write_string(row, 4, &item.scraped_at.to_rfc3339());
        }

        let data = workbook.save_to_buffer().unwrap_or_default();
        Ok((
            [
                (
                    header::CONTENT_TYPE,
                    "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet".to_string(),
                ),
                (
                    header::CONTENT_DISPOSITION,
                    format!("attachment; filename=\"run_{}.xlsx\"", run_id),
                ),
            ],
            data,
        ))
    } else if fmt == "csv" {
        let items: Vec<ScrapedItem> = serde_json::from_str(&raw_json).unwrap_or_default();
        let mut wtr = csv::Writer::from_writer(vec![]);
        let _ = wtr.write_record(["category", "title", "price", "url", "scraped_at"]);
        for item in items {
            let _ = wtr.write_record([
                item.category,
                item.title,
                item.price.unwrap_or_default(),
                item.url.unwrap_or_default(),
                item.scraped_at.to_rfc3339(),
            ]);
        }
        let data = wtr.into_inner().unwrap_or_default();
        Ok((
            [
                (header::CONTENT_TYPE, "text/csv; charset=utf-8".to_string()),
                (
                    header::CONTENT_DISPOSITION,
                    format!("attachment; filename=\"run_{}.csv\"", run_id),
                ),
            ],
            data,
        ))
    } else {
        Ok((
            [
                (header::CONTENT_TYPE, "application/json; charset=utf-8".to_string()),
                (
                    header::CONTENT_DISPOSITION,
                    format!("attachment; filename=\"run_{}.json\"", run_id),
                ),
            ],
            raw_json.into_bytes(),
        ))
    }
}

#[utoipa::path(
    get,
    path = "/api/v1/dashboard/stats",
    security(("bearer_auth" = [])),
    responses((status = 200, description = "Dashboard summary stats", body = DashboardStats)),
    tag = "Dashboard"
)]
pub async fn dashboard_stats(
    State(state): State<AppState>,
    Extension(claims): Extension<Claims>,
) -> Result<Json<DashboardStats>, (StatusCode, Json<Value>)> {
    let total_scenarios = repository::count_scenarios(&state.db, &claims.sub)
        .await
        .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, Json(json!({ "error": e.to_string() }))))?;
    let total_runs = repository::count_runs_by_status(&state.db, &claims.sub, None)
        .await
        .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, Json(json!({ "error": e.to_string() }))))?;
    let completed_runs = repository::count_runs_by_status(&state.db, &claims.sub, Some("completed"))
        .await
        .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, Json(json!({ "error": e.to_string() }))))?;
    let failed_runs = repository::count_runs_by_status(&state.db, &claims.sub, Some("failed"))
        .await
        .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, Json(json!({ "error": e.to_string() }))))?;
    let running_runs = repository::count_runs_by_status(&state.db, &claims.sub, Some("running"))
        .await
        .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, Json(json!({ "error": e.to_string() }))))?;
    let recent_runs = repository::list_runs(&state.db, &claims.sub, None, 5, 0)
        .await
        .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, Json(json!({ "error": e.to_string() }))))?;

    Ok(Json(DashboardStats {
        total_scenarios,
        total_runs,
        completed_runs,
        failed_runs,
        running_runs,
        recent_runs,
    }))
}

#[utoipa::path(
    get,
    path = "/api/v1/scenarios/items",
    security(("bearer_auth" = [])),
    params(
        ("app_type" = Option<String>, Query, description = "Filter by app_type (e.g. ecommerce, news)"),
        ("scenario_id" = Option<String>, Query, description = "Filter by scenario_id"),
        ("run_id" = Option<String>, Query, description = "Filter by run_id"),
        ("q" = Option<String>, Query, description = "Search keyword in title or attributes"),
        ("page" = Option<i64>, Query, description = "Page number (default 1)"),
        ("per_page" = Option<i64>, Query, description = "Items per page (default 20)")
    ),
    responses((status = 200, description = "List scraped items", body = [ScrapedItemRow])),
    tag = "Scenarios"
)]
pub async fn list_items(
    State(state): State<AppState>,
    Extension(claims): Extension<Claims>,
    Query(query): Query<ItemListQuery>,
) -> Result<Json<Vec<ScrapedItemRow>>, (StatusCode, Json<Value>)> {
    let page = query.page.unwrap_or(1).max(1);
    let per_page = query.per_page.unwrap_or(20).clamp(1, 100);
    let offset = (page - 1) * per_page;

    repository::list_scraped_items(
        &state.db,
        &claims.sub,
        query.app_type.as_deref(),
        query.scenario_id.as_deref(),
        query.run_id.as_deref(),
        query.q.as_deref(),
        per_page,
        offset,
    )
    .await
    .map(Json)
    .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, Json(json!({ "error": e.to_string() }))))
}

#[utoipa::path(
    post,
    path = "/api/v1/scenarios/preview",
    security(("bearer_auth" = [])),
    request_body = PreviewRequest,
    responses((status = 200, description = "Preview scraped items (max 5)"), (status = 400, description = "Invalid config")),
    tag = "Scenarios"
)]
pub async fn preview_scenario(
    Json(payload): Json<PreviewRequest>,
) -> Result<Json<Vec<ScrapedItem>>, (StatusCode, Json<Value>)> {
    let mut category_cfg: CategoryConfig = serde_json::from_str(&payload.config_json)
        .map_err(|e| (StatusCode::BAD_REQUEST, Json(json!({ "error": format!("Invalid config_json: {}", e) }))))?;
    category_cfg.start_url = payload.start_url;

    let wd_url = std::env::var("WEBDRIVER_URL").unwrap_or_else(|_| "http://localhost:9515".to_string());
    let headless = std::env::var("HEADLESS")
        .ok()
        .and_then(|v| v.parse::<bool>().ok())
        .unwrap_or(true);

    let wd_cfg = WebDriverConfig {
        url: wd_url,
        driver_path: None,
        proxy_url: None,
        user_agent: None,
        browser: "chrome".to_string(),
        headless,
        page_load_timeout_secs: 30,
        implicit_wait_secs: 5,
    };
    let scraper_cfg = ScraperConfig {
        default_delay_ms: 500,
        max_retries: 1,
        screenshot_on_error: false,
        screenshot_dir: "artifacts/screenshots".to_string(),
        output_dir: "output".to_string(),
    };

    let driver = browser::driver::init_driver(&wd_cfg)
        .await
        .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, Json(json!({ "error": e.to_string() }))))?;

    let mut items = scraper::engine::run_scraper(&driver, &[category_cfg], &scraper_cfg, None).await;
    browser::driver::close_driver(driver).await;
    items.truncate(5);

    Ok(Json(items))
}

#[utoipa::path(
    post,
    path = "/api/v1/scenarios/{id}/clone",
    security(("bearer_auth" = [])),
    params(("id" = String, Path, description = "Scenario ID")),
    responses((status = 201, description = "Scenario cloned", body = Scenario), (status = 404, description = "Not found")),
    tag = "Scenarios"
)]
pub async fn clone_scenario(
    State(state): State<AppState>,
    Extension(claims): Extension<Claims>,
    Path(id): Path<String>,
) -> Result<(StatusCode, Json<Scenario>), (StatusCode, Json<Value>)> {
    let orig = repository::find_scenario(&state.db, &id, &claims.sub)
        .await
        .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, Json(json!({ "error": e.to_string() }))))?
        .ok_or((StatusCode::NOT_FOUND, Json(json!({ "error": "Scenario not found" }))))?;

    let cloned = Scenario {
        id: Uuid::new_v4().to_string(),
        user_id: claims.sub,
        name: format!("{} (Copy)", orig.name),
        app_type: orig.app_type,
        start_url: orig.start_url,
        config_json: orig.config_json,
        created_at: Utc::now().to_rfc3339(),
    };

    repository::create_scenario(&state.db, &cloned)
        .await
        .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, Json(json!({ "error": e.to_string() }))))?;

    Ok((StatusCode::CREATED, Json(cloned)))
}

#[utoipa::path(
    delete,
    path = "/api/v1/scenarios/runs/{run_id}",
    security(("bearer_auth" = [])),
    params(("run_id" = String, Path, description = "Run ID")),
    responses((status = 204, description = "Run deleted"), (status = 404, description = "Not found")),
    tag = "Scenarios"
)]
pub async fn delete_run(
    State(state): State<AppState>,
    Extension(claims): Extension<Claims>,
    Path(run_id): Path<String>,
) -> Result<StatusCode, (StatusCode, Json<Value>)> {
    let affected = repository::delete_run(&state.db, &run_id, &claims.sub)
        .await
        .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, Json(json!({ "error": e.to_string() }))))?;

    if affected == 0 {
        return Err((StatusCode::NOT_FOUND, Json(json!({ "error": "Run not found" }))));
    }
    Ok(StatusCode::NO_CONTENT)
}

#[utoipa::path(
    get,
    path = "/api/v1/scenarios/export",
    security(("bearer_auth" = [])),
    responses((status = 200, description = "Export scenarios as JSON", body = [Scenario])),
    tag = "Scenarios"
)]
pub async fn export_scenarios(
    State(state): State<AppState>,
    Extension(claims): Extension<Claims>,
) -> Result<impl IntoResponse, (StatusCode, Json<Value>)> {
    let scenarios = repository::list_scenarios(&state.db, &claims.sub)
        .await
        .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, Json(json!({ "error": e.to_string() }))))?;

    let json_bytes = serde_json::to_vec_pretty(&scenarios).unwrap_or_default();
    Ok((
        [
            (header::CONTENT_TYPE, "application/json; charset=utf-8".to_string()),
            (
                header::CONTENT_DISPOSITION,
                "attachment; filename=\"scenarios_backup.json\"".to_string(),
            ),
        ],
        json_bytes,
    ))
}

#[utoipa::path(
    post,
    path = "/api/v1/scenarios/import",
    security(("bearer_auth" = [])),
    request_body = Vec<CreateScenarioRequest>,
    responses((status = 201, description = "Scenarios imported", body = [Scenario])),
    tag = "Scenarios"
)]
pub async fn import_scenarios(
    State(state): State<AppState>,
    Extension(claims): Extension<Claims>,
    Json(payload): Json<Vec<CreateScenarioRequest>>,
) -> Result<(StatusCode, Json<Vec<Scenario>>), (StatusCode, Json<Value>)> {
    let mut created = Vec::with_capacity(payload.len());
    for req in payload {
        let scenario = Scenario {
            id: Uuid::new_v4().to_string(),
            user_id: claims.sub.clone(),
            name: req.name,
            app_type: req.app_type.unwrap_or_else(|| "general".to_string()),
            start_url: req.start_url,
            config_json: req.config_json,
            created_at: Utc::now().to_rfc3339(),
        };
        repository::create_scenario(&state.db, &scenario)
            .await
            .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, Json(json!({ "error": e.to_string() }))))?;
        created.push(scenario);
    }
    Ok((StatusCode::CREATED, Json(created)))
}
