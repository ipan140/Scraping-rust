use crate::api::AppState;
use crate::auth::model::Claims;
use crate::browser;
use crate::config::model::{CategoryConfig, ScraperConfig, WebDriverConfig};
use crate::scenario::model::ScrapeRun;
use crate::scenario::repository as scenario_repo;
use crate::scraper;
use crate::webhook::notifier;
use axum::{
    extract::{Extension, Path, State},
    http::StatusCode,
    Json,
};
use chrono::{DateTime, Utc};
use cron::Schedule as CronSchedule;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sqlx::{FromRow, PgPool};
use std::str::FromStr;
use std::time::Duration;
use tracing::{info, warn};
use uuid::Uuid;

#[derive(Debug, Clone, FromRow, Serialize, utoipa::ToSchema)]
pub struct Schedule {
    pub id: String,
    pub scenario_id: String,
    pub user_id: String,
    pub cron_expr: String,
    pub enabled: bool,
    pub last_run_at: Option<String>,
    pub created_at: String,
}

#[derive(Debug, Deserialize, utoipa::ToSchema)]
pub struct CreateScheduleRequest {
    pub scenario_id: String,
    /// Cron expression (6 or 7 fields, e.g. "0 0 * * * *" for every hour)
    #[schema(example = "0 0 * * * *")]
    pub cron_expr: String,
}

#[utoipa::path(
    get,
    path = "/api/v1/schedules",
    security(("bearer_auth" = [])),
    responses((status = 200, description = "List schedules", body = [Schedule])),
    tag = "Schedules"
)]
pub async fn list_schedules(
    State(state): State<AppState>,
    Extension(claims): Extension<Claims>,
) -> Result<Json<Vec<Schedule>>, (StatusCode, Json<Value>)> {
    sqlx::query_as::<_, Schedule>(
        "SELECT id, scenario_id, user_id, cron_expr, enabled, last_run_at, created_at FROM schedules WHERE user_id = $1 ORDER BY created_at DESC",
    )
    .bind(&claims.sub)
    .fetch_all(&state.db)
    .await
    .map(Json)
    .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, Json(json!({ "error": e.to_string() }))))
}

#[utoipa::path(
    post,
    path = "/api/v1/schedules",
    security(("bearer_auth" = [])),
    request_body = CreateScheduleRequest,
    responses((status = 201, description = "Schedule created", body = Schedule), (status = 400, description = "Invalid cron expression")),
    tag = "Schedules"
)]
pub async fn create_schedule(
    State(state): State<AppState>,
    Extension(claims): Extension<Claims>,
    Json(payload): Json<CreateScheduleRequest>,
) -> Result<(StatusCode, Json<Schedule>), (StatusCode, Json<Value>)> {
    if CronSchedule::from_str(&payload.cron_expr).is_err() {
        return Err((
            StatusCode::BAD_REQUEST,
            Json(json!({ "error": "Invalid cron expression (expected 6-field format like '0 0 * * * *')" })),
        ));
    }

    let sched = Schedule {
        id: Uuid::new_v4().to_string(),
        scenario_id: payload.scenario_id,
        user_id: claims.sub,
        cron_expr: payload.cron_expr,
        enabled: true,
        last_run_at: None,
        created_at: Utc::now().to_rfc3339(),
    };

    sqlx::query(
        "INSERT INTO schedules (id, scenario_id, user_id, cron_expr, enabled, created_at) VALUES ($1, $2, $3, $4, $5, $6)",
    )
    .bind(&sched.id)
    .bind(&sched.scenario_id)
    .bind(&sched.user_id)
    .bind(&sched.cron_expr)
    .bind(sched.enabled)
    .bind(&sched.created_at)
    .execute(&state.db)
    .await
    .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, Json(json!({ "error": e.to_string() }))))?;

    Ok((StatusCode::CREATED, Json(sched)))
}

#[utoipa::path(
    delete,
    path = "/api/v1/schedules/{id}",
    security(("bearer_auth" = [])),
    params(("id" = String, Path, description = "Schedule ID")),
    responses((status = 204, description = "Schedule deleted"), (status = 404, description = "Not found")),
    tag = "Schedules"
)]
pub async fn delete_schedule(
    State(state): State<AppState>,
    Extension(claims): Extension<Claims>,
    Path(id): Path<String>,
) -> Result<StatusCode, (StatusCode, Json<Value>)> {
    let res = sqlx::query("DELETE FROM schedules WHERE id = $1 AND user_id = $2")
        .bind(&id)
        .bind(&claims.sub)
        .execute(&state.db)
        .await
        .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, Json(json!({ "error": e.to_string() }))))?;

    if res.rows_affected() == 0 {
        return Err((StatusCode::NOT_FOUND, Json(json!({ "error": "Schedule not found" }))));
    }
    Ok(StatusCode::NO_CONTENT)
}

#[utoipa::path(
    patch,
    path = "/api/v1/schedules/{id}/toggle",
    security(("bearer_auth" = [])),
    params(("id" = String, Path, description = "Schedule ID")),
    responses((status = 200, description = "Schedule toggled", body = Schedule), (status = 404, description = "Not found")),
    tag = "Schedules"
)]
pub async fn toggle_schedule(
    State(state): State<AppState>,
    Extension(claims): Extension<Claims>,
    Path(id): Path<String>,
) -> Result<Json<Schedule>, (StatusCode, Json<Value>)> {
    sqlx::query_as::<_, Schedule>(
        "UPDATE schedules SET enabled = NOT enabled WHERE id = $1 AND user_id = $2 RETURNING id, scenario_id, user_id, cron_expr, enabled, last_run_at, created_at",
    )
    .bind(&id)
    .bind(&claims.sub)
    .fetch_optional(&state.db)
    .await
    .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, Json(json!({ "error": e.to_string() }))))?
    .map(Json)
    .ok_or((StatusCode::NOT_FOUND, Json(json!({ "error": "Schedule not found" }))))
}

pub fn start_scheduler(db: PgPool) {
    tokio::spawn(async move {
        info!("Cron scheduler started");
        loop {
            tokio::time::sleep(Duration::from_secs(30)).await;
            let schedules = match sqlx::query_as::<_, Schedule>(
                "SELECT id, scenario_id, user_id, cron_expr, enabled, last_run_at, created_at FROM schedules WHERE enabled = TRUE",
            )
            .fetch_all(&db)
            .await
            {
                Ok(s) => s,
                Err(e) => {
                    warn!("Scheduler failed to fetch schedules: {}", e);
                    continue;
                }
            };

            let now = Utc::now();
            for sched in schedules {
                let Ok(parsed_cron) = CronSchedule::from_str(&sched.cron_expr) else {
                    continue;
                };

                let last_run = sched
                    .last_run_at
                    .as_deref()
                    .and_then(|s| DateTime::parse_from_rfc3339(s).ok())
                    .map(|dt| dt.with_timezone(&Utc))
                    .unwrap_or_else(|| now - chrono::Duration::minutes(2));

                if let Some(next_tick) = parsed_cron.after(&last_run).next() {
                    if next_tick <= now {
                        let _ = sqlx::query("UPDATE schedules SET last_run_at = $1 WHERE id = $2")
                            .bind(now.to_rfc3339())
                            .bind(&sched.id)
                            .execute(&db)
                            .await;

                        trigger_scheduled_run(db.clone(), sched.scenario_id, sched.user_id).await;
                    }
                }
            }
        }
    });
}

async fn trigger_scheduled_run(db: PgPool, scenario_id: String, user_id: String) {
    let Ok(Some(scenario)) = scenario_repo::find_scenario(&db, &scenario_id, &user_id).await else {
        return;
    };
    let Ok(category_cfg) = serde_json::from_str::<CategoryConfig>(&scenario.config_json) else {
        return;
    };

    let run = ScrapeRun {
        id: Uuid::new_v4().to_string(),
        scenario_id: scenario.id.clone(),
        user_id: user_id.clone(),
        status: "running".to_string(),
        total_items: 0,
        result_json: None,
        error_message: None,
        started_at: Utc::now().to_rfc3339(),
        finished_at: None,
    };
    if scenario_repo::create_run(&db, &run).await.is_err() {
        return;
    }

    tokio::spawn(async move {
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
                let _ = scenario_repo::insert_scraped_items(&db, &run.id, &scenario.id, &user_id, &scenario.app_type, &items).await;
                let _ = scenario_repo::update_run_completed(&db, &run.id, total, &json_str, &Utc::now().to_rfc3339()).await;
                let _ = crate::notification::repository::create_notification(
                    &db,
                    &user_id,
                    "Scheduled Scraping Selesai",
                    &format!("Scenario '{}' selesai: {} item ditemukan.", scenario.name, total),
                )
                .await;
                notifier::notify_run_finished(&db, &user_id, &scenario.name, "completed", total, None).await;
            }
            Err(e) => {
                let err_msg = e.to_string();
                let _ = scenario_repo::update_run_failed(&db, &run.id, &err_msg, &Utc::now().to_rfc3339()).await;
                let _ = crate::notification::repository::create_notification(
                    &db,
                    &user_id,
                    "Scheduled Scraping Gagal",
                    &format!("Scenario '{}' gagal: {}", scenario.name, err_msg),
                )
                .await;
                notifier::notify_run_finished(&db, &user_id, &scenario.name, "failed", 0, Some(&err_msg)).await;
            }
        }
    });
}

pub fn start_cleanup_job(db: PgPool, retention_days: i64) {
    tokio::spawn(async move {
        info!(retention_days, "Auto-cleanup job started");
        loop {
            let cutoff = (Utc::now() - chrono::Duration::days(retention_days)).to_rfc3339();
            let _ = sqlx::query("DELETE FROM scraped_items WHERE scraped_at < $1")
                .bind(&cutoff)
                .execute(&db)
                .await;
            let _ = sqlx::query("DELETE FROM scrape_runs WHERE started_at < $1")
                .bind(&cutoff)
                .execute(&db)
                .await;

            if let Ok(mut entries) = tokio::fs::read_dir("artifacts/screenshots").await {
                let max_age = Duration::from_secs((retention_days as u64) * 86400);
                while let Ok(Some(entry)) = entries.next_entry().await {
                    if let Ok(meta) = entry.metadata().await {
                        if let Ok(modified) = meta.modified() {
                            if modified.elapsed().unwrap_or_default() > max_age {
                                let _ = tokio::fs::remove_file(entry.path()).await;
                            }
                        }
                    }
                }
            }

            tokio::time::sleep(Duration::from_secs(86400)).await;
        }
    });
}
