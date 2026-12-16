use serde::{Deserialize, Serialize};
use sqlx::FromRow;
use utoipa::ToSchema;

#[derive(Debug, Clone, FromRow, Serialize, ToSchema)]
pub struct Scenario {
    pub id: String,
    pub user_id: String,
    pub name: String,
    pub start_url: String,
    pub config_json: String,
    pub created_at: String,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct CreateScenarioRequest {
    #[schema(example = "electronics")]
    pub name: String,
    #[schema(example = "https://example.com/electronics")]
    pub start_url: String,
    /// JSON string matching CategoryConfig (pagination, selectors, dynamic_attributes)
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
