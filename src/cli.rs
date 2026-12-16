use clap::{Parser, ValueEnum};
use std::path::PathBuf;

#[derive(Debug, Clone, ValueEnum)]
pub enum OutputFormat {
    Json,
    Jsonl,
    Csv,
}

#[derive(Parser, Debug)]
#[command(name = "scraper-rust", version, about = "Configurable WebDriver scraper in Rust")]
pub struct CliArgs {
    /// Filter scraping to a specific category name
    #[arg(short, long)]
    pub category: Option<String>,

    /// Output format (json, jsonl, csv)
    #[arg(short, long, value_enum, default_value_t = OutputFormat::Json)]
    pub format: OutputFormat,

    /// Override headless mode (true/false)
    #[arg(long)]
    pub headless: Option<bool>,

    /// Path to the config directory
    #[arg(long, default_value = "config")]
    pub config: PathBuf,

    /// Run one-off CLI scraper instead of starting the API server
    #[arg(long)]
    pub scrape: bool,
}
