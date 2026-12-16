pub mod model;

use crate::cli::CliArgs;
use crate::error::{AppError, Result};
use model::{AppConfig, CategoriesConfig};
use std::fs;
use std::path::Path;

pub struct LoadedConfig {
    pub app: AppConfig,
    pub categories: CategoriesConfig,
}

pub fn load_config(config_dir: &Path, cli: &CliArgs) -> Result<LoadedConfig> {
    let _ = dotenvy::dotenv();

    let app_path = config_dir.join("app.yaml");
    let categories_path = config_dir.join("categories.yaml");

    let app_str = fs::read_to_string(&app_path).map_err(|e| {
        AppError::Config(format!("Failed to read {}: {}", app_path.display(), e))
    })?;
    let mut app: AppConfig = serde_yaml::from_str(&app_str)?;

    if let Ok(env_url) = std::env::var("WEBDRIVER_URL") {
        if !env_url.trim().is_empty() {
            app.webdriver.url = env_url;
        }
    }

    if let Ok(env_headless) = std::env::var("HEADLESS") {
        if let Ok(parsed) = env_headless.parse::<bool>() {
            app.webdriver.headless = parsed;
        }
    }

    if let Some(cli_headless) = cli.headless {
        app.webdriver.headless = cli_headless;
    }

    let categories_str = fs::read_to_string(&categories_path).map_err(|e| {
        AppError::Config(format!(
            "Failed to read {}: {}",
            categories_path.display(),
            e
        ))
    })?;
    let categories: CategoriesConfig = serde_yaml::from_str(&categories_str)?;

    validate_config(&app, &categories)?;

    Ok(LoadedConfig { app, categories })
}

fn validate_config(app: &AppConfig, categories: &CategoriesConfig) -> Result<()> {
    if app.webdriver.url.trim().is_empty() {
        return Err(AppError::Config("webdriver.url cannot be empty".into()));
    }
    if categories.categories.is_empty() {
        return Err(AppError::Config(
            "categories.yaml must define at least one category".into(),
        ));
    }
    for cat in &categories.categories {
        if cat.name.trim().is_empty() || cat.start_url.trim().is_empty() {
            return Err(AppError::Config(format!(
                "Category '{}' must have a non-empty name and start_url",
                cat.name
            )));
        }
    }
    Ok(())
}
