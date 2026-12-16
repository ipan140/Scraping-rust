use serde::{Deserialize, Serialize};
use sqlx::FromRow;
use utoipa::ToSchema;

#[derive(Debug, Clone, FromRow, Serialize, ToSchema)]
pub struct Scenario {
    pub id: String,
    pub user_id: String,
    pub name: String,
    pub app_type: String,
    pub start_url: String,
    pub config_json: String,
    pub created_at: String,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct CreateScenarioRequest {
    #[schema(example = "electronics")]
    pub name: String,
    #[schema(example = "ecommerce")]
    pub app_type: Option<String>,
    #[schema(example = "https://example.com/electronics")]
    pub start_url: String,
    /// JSON string matching CategoryConfig (pagination, selectors, dynamic_attributes)
    pub config_json: String,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct UpdateScenarioRequest {
    pub name: Option<String>,
    pub app_type: Option<String>,
    pub start_url: Option<String>,
    pub config_json: Option<String>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct RunListQuery {
    pub status: Option<String>,
    pub page: Option<i64>,
    pub per_page: Option<i64>,
}

#[derive(Debug, Clone, FromRow, Serialize, ToSchema)]
pub struct ScrapeRun {

#[derive(Debug, Deserialize, ToSchema)]
pub struct ExportQuery {
    /// Output format: json or csv (default: json)
    pub format: Option<String>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct DashboardStats {
    pub total_scenarios: i64,
    pub total_runs: i64,
    pub completed_runs: i64,
    pub failed_runs: i64,
    pub running_runs: i64,
    pub recent_runs: Vec<ScrapeRun>,
}

#[derive(Debug, Clone, FromRow, Serialize, ToSchema)]
pub struct ScrapedItemRow {
    pub id: String,
    pub run_id: String,
    pub scenario_id: String,
    pub user_id: String,
    pub app_type: String,
    pub category: String,
    pub title: String,
    pub price: Option<String>,
    pub url: Option<String>,
    pub attributes_json: String,
    pub scraped_at: String,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct ItemListQuery {
    pub app_type: Option<String>,
    pub scenario_id: Option<String>,
    pub run_id: Option<String>,
    /// Search keyword in title or attributes
    pub q: Option<String>,
    pub page: Option<i64>,
    pub per_page: Option<i64>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct PreviewRequest {
    #[schema(example = "https://example.com/electronics")]
    pub start_url: String,
    /// JSON string matching CategoryConfig
    pub config_json: String,
}

#[derive(Debug, Clone, FromRow, Serialize, ToSchema)]
pub struct ScrapeRun {
    pub id: String,
    pub scenario_id: String,
    pub user_id: String,
    pub status: String,
    pub total_items: i32,
    pub result_json: Option<String>,
    pub error_message: Option<String>,
    pub started_at: String,
    pub finished_at: Option<String>,
}
