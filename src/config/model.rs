use serde::Deserialize;
use std::collections::HashMap;

#[derive(Debug, Clone, Deserialize)]
pub struct AppConfig {
    pub webdriver: WebDriverConfig,
    pub scraper: ScraperConfig,
}

#[derive(Debug, Clone, Deserialize)]
pub struct WebDriverConfig {
    pub url: String,
    #[serde(default)]
    pub driver_path: Option<String>,
    #[serde(default)]
    pub proxy_url: Option<String>,
    #[serde(default)]
    pub user_agent: Option<String>,
    pub browser: String,
    pub headless: bool,
    pub page_load_timeout_secs: u64,
    pub implicit_wait_secs: u64,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ScraperConfig {
    pub default_delay_ms: u64,
    pub max_retries: u32,
    pub screenshot_on_error: bool,
    pub screenshot_dir: String,
    pub output_dir: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct CategoriesConfig {
    pub categories: Vec<CategoryConfig>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct CategoryConfig {
    pub name: String,
    pub start_url: String,
    pub pagination: PaginationConfig,
    pub selectors: ItemSelectors,
    #[serde(default)]
    pub dynamic_attributes: HashMap<String, String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum PaginationConfig {
    NextButton {
        selector: String,
        max_pages: u32,
    },
    QueryParam {
        param_name: String,
        max_pages: u32,
    },
    None,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ItemSelectors {
    pub item_container: String,
    pub title: String,
    pub price: Option<String>,
    pub url: Option<String>,
}
