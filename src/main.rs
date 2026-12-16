mod browser;
mod cli;
mod config;
mod error;
mod model;
mod scraper;
mod storage;

use clap::Parser;
use cli::{CliArgs, OutputFormat};
use error::Result;
use tracing::info;
use tracing_subscriber::EnvFilter;

#[tokio::main]
async fn main() -> Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info")),
        )
        .init();

    let args = CliArgs::parse();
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
