use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScrapedItem {
    pub category: String,
    pub title: String,
    pub price: Option<String>,
    pub url: Option<String>,
    pub attributes: HashMap<String, String>,
    pub scraped_at: DateTime<Utc>,
}
