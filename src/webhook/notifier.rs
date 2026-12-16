use crate::webhook::repository;
use serde_json::json;
use sqlx::PgPool;
use tracing::warn;

pub async fn notify_run_finished(
    pool: &PgPool,
    user_id: &str,
    scenario_name: &str,
    status: &str,
    total_items: i32,
    error_message: Option<&str>,
) {
    let webhooks = match repository::list_enabled_webhooks(pool, user_id).await {
        Ok(list) => list,
        Err(e) => {
            warn!("Failed to load webhooks: {}", e);
            return;
        }
    };

    if webhooks.is_empty() {
        return;
    }

    let message = match error_message {
        Some(err) => format!(
            "[scraper-rust] Scenario '{}' {}: {}",
            scenario_name, status, err
        ),
        None => format!(
            "[scraper-rust] Scenario '{}' {}: {} items scraped",
            scenario_name, status, total_items
        ),
    };

    let payload = json!({
        "content": message,
        "text": message,
        "scenario": scenario_name,
        "status": status,
        "total_items": total_items,
        "error": error_message,
    });

    let client = reqwest::Client::new();
    for wh in webhooks {
        if let Err(e) = client.post(&wh.url).json(&payload).send().await {
            warn!(webhook = %wh.name, error = %e, "Failed to send webhook notification");
        }
    }
}
