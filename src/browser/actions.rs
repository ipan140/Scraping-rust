use crate::error::Result;
use chrono::Utc;
use std::path::Path;
use thirtyfour::prelude::*;
use tracing::{debug, warn};

pub async fn goto_url(driver: &WebDriver, url: &str) -> Result<()> {
    debug!(url = %url, "Navigating to URL");
    driver.goto(url).await?;
    Ok(())
}

pub async fn wait_for_selector(driver: &WebDriver, selector: &str) -> Result<Vec<WebElement>> {
    let elements = driver.find_all(By::Css(selector)).await?;
    Ok(elements)
}

pub async fn scroll_to_bottom(driver: &WebDriver) -> Result<()> {
    driver
        .execute("window.scrollTo(0, document.body.scrollHeight);", vec![])
        .await?;
    Ok(())
}

pub async fn click_next_page(driver: &WebDriver, selector: &str) -> Result<bool> {
    match driver.find(By::Css(selector)).await {
        Ok(el) => {
            if el.is_displayed().await.unwrap_or(false) && el.is_enabled().await.unwrap_or(false) {
                el.click().await?;
                Ok(true)
            } else {
                Ok(false)
            }
        }
        Err(_) => Ok(false),
    }
}

pub async fn capture_error_screenshot(
    driver: &WebDriver,
    screenshot_dir: &str,
    category: &str,
) -> Option<String> {
    let dir = Path::new(screenshot_dir);
    if let Err(e) = std::fs::create_dir_all(dir) {
        warn!("Failed to create screenshot directory: {}", e);
        return None;
    }

    let ts = Utc::now().format("%Y%m%d_%H%M%S");
    let filename = format!("{}_{}.png", category, ts);
    let path = dir.join(filename);

    match driver.screenshot(&path).await {
        Ok(_) => Some(path.display().to_string()),
        Err(e) => {
            warn!("Failed to capture screenshot: {}", e);
            None
        }
    }
}
