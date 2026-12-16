mod api;
mod api_key;
mod artifacts;
mod audit;
mod auth;
mod browser;
mod cli;
mod config;
mod error;
mod model;
mod notification;
mod scenario;
mod scraper;
mod storage;
mod webhook;

use clap::Parser;
use cli::{CliArgs, OutputFormat};
use error::Result;
use sqlx::postgres::PgPoolOptions;
use tracing::info;
use tracing_subscriber::EnvFilter;

#[tokio::main]
async fn main() -> Result<()> {
    let _ = dotenvy::dotenv();

    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info")),
        )
        .init();

    let args = CliArgs::parse();

    if !args.scrape {
        return run_api_server().await;
    }

    let loaded = config::load_config(&args.config, &args)?;
    let driver = browser::driver::init_driver(&loaded.app.webdriver).await?;

    let items = scraper::engine::run_scraper(
        &driver,
        &loaded.categories.categories,
        &loaded.app.scraper,
        args.category.as_deref(),
    )
    .await;

    browser::driver::close_driver(driver).await;

    let output_path = match args.format {
        OutputFormat::Json => {
            storage::json_writer::write_json(&items, &loaded.app.scraper.output_dir, "results.json")?
        }
        OutputFormat::Jsonl => storage::json_writer::write_jsonl(
            &items,
            &loaded.app.scraper.output_dir,
            "results.jsonl",
        )?,
        OutputFormat::Csv => {
            storage::csv_writer::write_csv(&items, &loaded.app.scraper.output_dir, "results.csv")?
        }
    };

    info!(total_items = items.len(), output = %output_path, "Scraping completed");
    Ok(())
}

async fn run_api_server() -> Result<()> {
    let db_url = std::env::var("DATABASE_URL")
        .unwrap_or_else(|_| "postgres://postgres:postgres@localhost:5432/scraper_rust".to_string());
    let jwt_secret = std::env::var("JWT_SECRET")
        .unwrap_or_else(|_| "change-this-to-a-strong-secret-key".to_string());
    let addr = std::env::var("API_ADDR").unwrap_or_else(|_| "0.0.0.0:3500".to_string());

    ensure_database_exists(&db_url).await?;

    let pool = PgPoolOptions::new()
        .max_connections(5)
        .connect(&db_url)
        .await
        .map_err(|e| error::AppError::Config(format!("Database connection failed: {}", e)))?;

    let migration_sql = concat!(
        include_str!("../migrations/0001_users.sql"),
        "\n",
        include_str!("../migrations/0002_scenarios.sql"),
        "\n",
        include_str!("../migrations/0003_schedules_webhooks.sql"),
        "\n",
        include_str!("../migrations/0004_scraped_items.sql"),
        "\n",
        include_str!("../migrations/0005_notifications.sql"),
        "\n",
        include_str!("../migrations/0006_api_keys_audit_dedup.sql")
    );
    sqlx::raw_sql(migration_sql)
        .execute(&pool)
        .await
        .map_err(|e| error::AppError::Config(format!("Migration failed: {}", e)))?;

    let state = api::AppState {
        db: pool.clone(),
        jwt_secret,
        driver_semaphore: std::sync::Arc::new(tokio::sync::Semaphore::new(3)),
    };

    scenario::scheduler::start_scheduler(pool.clone());
    scenario::scheduler::start_cleanup_job(pool, 30);

    let app = api::build_router(state);
    let listener = tokio::net::TcpListener::bind(&addr).await?;
    info!("API server listening on http://{}", addr);
    info!("Swagger UI available at http://{}/docs", addr);

    axum::serve(listener, app).await?;
    Ok(())
}

async fn ensure_database_exists(db_url: &str) -> Result<()> {
    let mut parsed = url::Url::parse(db_url)?;
    let db_name = parsed.path().trim_start_matches('/').to_string();
    if db_name.is_empty() || db_name == "postgres" {
        return Ok(());
    }

    parsed.set_path("/postgres");
    let admin_pool = PgPoolOptions::new()
        .max_connections(1)
        .connect(parsed.as_str())
        .await
        .map_err(|e| error::AppError::Config(format!("Database connection failed: {}", e)))?;

    let exists: Option<(i32,)> =
        sqlx::query_as("SELECT 1 FROM pg_database WHERE datname = $1")
            .bind(&db_name)
            .fetch_optional(&admin_pool)
            .await
            .map_err(|e| error::AppError::Config(format!("Failed to check database: {}", e)))?;

    if exists.is_none() {
        let create_sql = format!("CREATE DATABASE \"{}\"", db_name.replace('"', ""));
        sqlx::query(&create_sql)
            .execute(&admin_pool)
            .await
            .map_err(|e| error::AppError::Config(format!("Failed to create database: {}", e)))?;
        info!(database = %db_name, "Created PostgreSQL database automatically");
    }

    admin_pool.close().await;
    Ok(())
}
