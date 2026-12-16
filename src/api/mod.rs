use crate::api_key;
use crate::api_key::model::{ApiKey, CreateApiKeyRequest};
use crate::artifacts;
use crate::audit::{self, AuditLog};
use crate::notification;
use crate::notification::model::{Notification, NotificationListResponse};
use crate::auth;
use crate::auth::model::{
    AuthResponse, LoginRequest, RegisterRequest, UpdateProfileRequest, UserResponse,
};
use crate::scenario;
use crate::scenario::model::{
    CreateScenarioRequest, DashboardStats, ExportQuery, ItemListQuery, PreviewRequest,
    RunListQuery, Scenario, ScrapeRun, ScrapedItemRow, UpdateScenarioRequest,
};
use crate::scenario::scheduler::{CreateScheduleRequest, Schedule};
use crate::webhook;
use crate::webhook::model::{CreateWebhookRequest, UpdateWebhookRequest, Webhook};
use axum::{
    middleware,
    routing::{get, patch, post},
    Router,
};
use sqlx::PgPool;
use std::sync::Arc;
use tokio::sync::Semaphore;
use tower_http::cors::CorsLayer;
use utoipa::{
    openapi::security::{HttpAuthScheme, HttpBuilder, SecurityScheme},
    Modify, OpenApi,
};
use utoipa_swagger_ui::SwaggerUi;

#[derive(Clone)]
pub struct AppState {
    pub db: PgPool,
    pub jwt_secret: String,
    pub driver_semaphore: Arc<Semaphore>,
}

#[utoipa::path(
    get,
    path = "/health",
    responses((status = 200, description = "Service health status")),
    tag = "System"
)]
pub async fn health_check(
    axum::extract::State(state): axum::extract::State<AppState>,
) -> axum::Json<serde_json::Value> {
    let db_ok = sqlx::query("SELECT 1").execute(&state.db).await.is_ok();
    axum::Json(serde_json::json!({
        "status": if db_ok { "ok" } else { "degraded" },
        "database": if db_ok { "connected" } else { "disconnected" }
    }))
}

struct SecurityAddon;

impl Modify for SecurityAddon {
    fn modify(&self, openapi: &mut utoipa::openapi::OpenApi) {
        if let Some(components) = openapi.components.as_mut() {
            components.add_security_scheme(
                "bearer_auth",
                SecurityScheme::Http(
                    HttpBuilder::new()
                        .scheme(HttpAuthScheme::Bearer)
                        .bearer_format("JWT")
                        .build(),
                ),
            );
        }
    }
}

#[derive(OpenApi)]
#[openapi(
    paths(
        auth::handler::register,
        auth::handler::login,
        auth::handler::me,
        auth::handler::update_me,
        scenario::handler::list_scenarios,
        scenario::handler::create_scenario,
        scenario::handler::update_scenario,
        scenario::handler::delete_scenario,
        scenario::handler::clone_scenario,
        scenario::handler::preview_scenario,
        scenario::handler::export_scenarios,
        scenario::handler::import_scenarios,
        scenario::handler::run_scenario,
        scenario::handler::list_runs,
        scenario::handler::list_items,
        scenario::handler::get_run,
        scenario::handler::delete_run,
        scenario::handler::export_run,
        scenario::handler::dashboard_stats,
        scenario::scheduler::list_schedules,
        scenario::scheduler::create_schedule,
        scenario::scheduler::delete_schedule,
        scenario::scheduler::toggle_schedule,
        webhook::handler::list_webhooks,
        webhook::handler::create_webhook,
        webhook::handler::update_webhook,
        webhook::handler::delete_webhook,
        webhook::handler::toggle_webhook,
        notification::handler::list_notifications,
        notification::handler::mark_read,
        notification::handler::mark_all_read,
        api_key::handler::list_api_keys,
        api_key::handler::create_api_key,
        api_key::handler::delete_api_key,
        audit::list_audit_logs,
        health_check,
        artifacts::get_screenshot,
    ),
    components(
        schemas(
            RegisterRequest,
            LoginRequest,
            UpdateProfileRequest,
            AuthResponse,
            UserResponse,
            Scenario,
            CreateScenarioRequest,
            UpdateScenarioRequest,
            PreviewRequest,
            RunListQuery,
            ItemListQuery,
            ExportQuery,
            DashboardStats,
            ScrapeRun,
            ScrapedItemRow,
            Schedule,
            CreateScheduleRequest,
            Webhook,
            CreateWebhookRequest,
            UpdateWebhookRequest,
            Notification,
            NotificationListResponse,
            ApiKey,
            CreateApiKeyRequest,
            AuditLog
        )
    ),
    modifiers(&SecurityAddon),
    tags(
        (name = "System", description = "Health check and system status"),
        (name = "Auth", description = "User registration, login, and profile endpoints"),
        (name = "API Keys", description = "Manage X-API-Key tokens for external integrations"),
        (name = "Scenarios", description = "Manage scraping scenarios and trigger runs"),
        (name = "Dashboard", description = "Dashboard summary and statistics"),
        (name = "Schedules", description = "Cron scheduler for automated scraping"),
        (name = "Webhooks", description = "Webhook notifications for run results"),
        (name = "Notifications", description = "In-app dashboard notifications"),
        (name = "Audit", description = "User activity audit logs"),
        (name = "Artifacts", description = "View error screenshots")
    ),
    info(
        title = "Scraper Rust Dashboard API",
        version = "0.1.0",
        description = "Backend API untuk dashboard scraper-rust"
    )
)]
pub struct ApiDoc;

pub fn build_router(state: AppState) -> Router {
    let public_auth = Router::new()
        .route("/register", post(auth::handler::register))
        .route("/login", post(auth::handler::login));

    let protected_auth = Router::new()
        .route("/me", get(auth::handler::me).put(auth::handler::update_me))
        .layer(middleware::from_fn_with_state(
            state.clone(),
            auth::middleware::auth_middleware,
        ));

    let protected_scenarios = Router::new()
        .route(
            "/",
            get(scenario::handler::list_scenarios).post(scenario::handler::create_scenario),
        )
        .route(
            "/{id}",
            get(scenario::handler::list_scenarios)
                .put(scenario::handler::update_scenario)
                .delete(scenario::handler::delete_scenario),
        )
        .route("/{id}/run", post(scenario::handler::run_scenario))
        .route("/{id}/clone", post(scenario::handler::clone_scenario))
        .route("/preview", post(scenario::handler::preview_scenario))
        .route("/export", get(scenario::handler::export_scenarios))
        .route("/import", post(scenario::handler::import_scenarios))
        .route("/runs", get(scenario::handler::list_runs))
        .route("/items", get(scenario::handler::list_items))
        .route(
            "/runs/{run_id}",
            get(scenario::handler::get_run).delete(scenario::handler::delete_run),
        )
        .route("/runs/{run_id}/export", get(scenario::handler::export_run))
        .layer(middleware::from_fn_with_state(
            state.clone(),
            auth::middleware::auth_middleware,
        ));

    let protected_dashboard = Router::new()
        .route("/stats", get(scenario::handler::dashboard_stats))
        .layer(middleware::from_fn_with_state(
            state.clone(),
            auth::middleware::auth_middleware,
        ));

    let protected_schedules = Router::new()
        .route(
            "/",
            get(scenario::scheduler::list_schedules).post(scenario::scheduler::create_schedule),
        )
        .route("/{id}", axum::routing::delete(scenario::scheduler::delete_schedule))
        .route("/{id}/toggle", patch(scenario::scheduler::toggle_schedule))
        .layer(middleware::from_fn_with_state(
            state.clone(),
            auth::middleware::auth_middleware,
        ));

    let protected_webhooks = Router::new()
        .route(
            "/",
            get(webhook::handler::list_webhooks).post(webhook::handler::create_webhook),
        )
        .route(
            "/{id}",
            axum::routing::put(webhook::handler::update_webhook)
                .delete(webhook::handler::delete_webhook),
        )
        .route("/{id}/toggle", patch(webhook::handler::toggle_webhook))
        .layer(middleware::from_fn_with_state(
            state.clone(),
            auth::middleware::auth_middleware,
        ));

    let protected_artifacts = Router::new()
        .route("/screenshots/{filename}", get(artifacts::get_screenshot))
        .layer(middleware::from_fn_with_state(
            state.clone(),
            auth::middleware::auth_middleware,
        ));

    let protected_notifications = Router::new()
        .route("/", get(notification::handler::list_notifications))
        .route("/{id}/read", patch(notification::handler::mark_read))
        .route("/read-all", patch(notification::handler::mark_all_read))
        .layer(middleware::from_fn_with_state(
            state.clone(),
            auth::middleware::auth_middleware,
        ));

    let protected_api_keys = Router::new()
        .route(
            "/",
            get(api_key::handler::list_api_keys).post(api_key::handler::create_api_key),
        )
        .route("/{id}", axum::routing::delete(api_key::handler::delete_api_key))
        .layer(middleware::from_fn_with_state(
            state.clone(),
            auth::middleware::auth_middleware,
        ));

    let protected_audit = Router::new()
        .route("/", get(audit::list_audit_logs))
        .layer(middleware::from_fn_with_state(
            state.clone(),
            auth::middleware::auth_middleware,
        ));

    let api_v1 = Router::new()
        .nest("/auth", public_auth.merge(protected_auth))
        .nest("/api-keys", protected_api_keys)
        .nest("/audit-logs", protected_audit)
        .nest("/scenarios", protected_scenarios)
        .nest("/dashboard", protected_dashboard)
        .nest("/schedules", protected_schedules)
        .nest("/webhooks", protected_webhooks)
        .nest("/notifications", protected_notifications)
        .nest("/artifacts", protected_artifacts);

    Router::new()
        .route("/health", get(health_check))
        .nest("/api/v1", api_v1)
        .merge(SwaggerUi::new("/docs").url("/api-docs/openapi.json", ApiDoc::openapi()))
        .layer(CorsLayer::permissive())
        .with_state(state)
}
