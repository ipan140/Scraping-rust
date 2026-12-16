use crate::auth;
use crate::auth::model::{
    AuthResponse, LoginRequest, RegisterRequest, UpdateProfileRequest, UserResponse,
};
use crate::scenario;
use crate::scenario::model::{
    CreateScenarioRequest, DashboardStats, ExportQuery, RunListQuery, Scenario, ScrapeRun,
    UpdateScenarioRequest,
};
use axum::{
    middleware,
    routing::{get, post},
    Router,
};
use sqlx::PgPool;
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
        scenario::handler::run_scenario,
        scenario::handler::list_runs,
        scenario::handler::get_run,
        scenario::handler::export_run,
        scenario::handler::dashboard_stats,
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
            RunListQuery,
            ExportQuery,
            DashboardStats,
            ScrapeRun
        )
    ),
    modifiers(&SecurityAddon),
    tags(
        (name = "Auth", description = "User registration, login, and profile endpoints"),
        (name = "Scenarios", description = "Manage scraping scenarios and trigger runs"),
        (name = "Dashboard", description = "Dashboard summary and statistics")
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
        .route("/runs", get(scenario::handler::list_runs))
        .route("/runs/{run_id}", get(scenario::handler::get_run))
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

    let api_v1 = Router::new()
        .nest("/auth", public_auth.merge(protected_auth))
        .nest("/scenarios", protected_scenarios)
        .nest("/dashboard", protected_dashboard);

    Router::new()
        .nest("/api/v1", api_v1)
        .merge(SwaggerUi::new("/docs").url("/api-docs/openapi.json", ApiDoc::openapi()))
        .layer(CorsLayer::permissive())
        .with_state(state)
}
