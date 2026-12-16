use crate::browser::actions;
use crate::config::model::{CategoryConfig, PaginationConfig, ScraperConfig};
use crate::error::Result;
use crate::model::ScrapedItem;
use crate::scraper::parser;
use std::time::Duration;
use thirtyfour::WebDriver;
use tokio::time::sleep;
use tracing::{error, info, warn};
use url::Url;

pub async fn run_scraper(
    driver: &WebDriver,
    categories: &[CategoryConfig],
    scraper_cfg: &ScraperConfig,
    category_filter: Option<&str>,
) -> Vec<ScrapedItem> {
    let mut all_items = Vec::new();

    for cat in categories {
        if let Some(filter) = category_filter {
            if cat.name != filter {
                continue;
            }
        }

        info!(category = %cat.name, "Starting category scrape");

        match scrape_category(driver, cat, scraper_cfg).await {
            Ok(mut items) => {
                info!(category = %cat.name, count = items.len(), "Finished category");
                all_items.append(&mut items);
            }
            Err(err) => {
                error!(category = %cat.name, error = %err, "Category scrape failed");
                if scraper_cfg.screenshot_on_error {
                    if let Some(path) = actions::capture_error_screenshot(
                        driver,
                        &scraper_cfg.screenshot_dir,
                        &cat.name,
                    )
                    .await
                    {
                        warn!(category = %cat.name, screenshot = %path, "Saved error screenshot");
                    }
                }
            }
        }

        sleep(Duration::from_millis(scraper_cfg.default_delay_ms)).await;
    }

    all_items
}

async fn scrape_category(
    driver: &WebDriver,
    cat: &CategoryConfig,
    scraper_cfg: &ScraperConfig,
) -> Result<Vec<ScrapedItem>> {
    let mut items = Vec::new();
    let mut page = 1u32;

    match &cat.pagination {
        PaginationConfig::None => {
            actions::goto_url(driver, &cat.start_url).await?;
            actions::scroll_to_bottom(driver).await?;
            let containers =
                actions::wait_for_selector(driver, &cat.selectors.item_container).await?;
            items.extend(parser::parse_items(&containers, cat).await?);
        }
        PaginationConfig::NextButton {
            selector,
            max_pages,
        } => {
            actions::goto_url(driver, &cat.start_url).await?;
            loop {
                actions::scroll_to_bottom(driver).await?;
                let containers =
                    actions::wait_for_selector(driver, &cat.selectors.item_container).await?;
                items.extend(parser::parse_items(&containers, cat).await?);

                if page >= *max_pages {
                    break;
                }
                if !actions::click_next_page(driver, selector).await? {
                    break;
                }
                page += 1;
                sleep(Duration::from_millis(scraper_cfg.default_delay_ms)).await;
            }
        }
        PaginationConfig::QueryParam {
            param_name,
            max_pages,
        } => {
            while page <= *max_pages {
                let mut parsed_url = Url::parse(&cat.start_url)?;
                parsed_url
                    .query_pairs_mut()
                    .append_pair(param_name, &page.to_string());

                actions::goto_url(driver, parsed_url.as_str()).await?;
                actions::scroll_to_bottom(driver).await?;
                let containers =
                    actions::wait_for_selector(driver, &cat.selectors.item_container).await?;

                if containers.is_empty() {
                    break;
                }

                items.extend(parser::parse_items(&containers, cat).await?);
                page += 1;
                sleep(Duration::from_millis(scraper_cfg.default_delay_ms)).await;
            }
        }
    }

    Ok(items)
}
