use crate::config::model::WebDriverConfig;
use crate::error::Result;
use std::time::Duration;
use thirtyfour::prelude::*;
use tracing::info;

pub async fn init_driver(cfg: &WebDriverConfig) -> Result<WebDriver> {
    info!(
        url = %cfg.url,
        browser = %cfg.browser,
        headless = cfg.headless,
        "Initializing WebDriver"
    );

    let mut caps = DesiredCapabilities::chrome();
    if cfg.headless {
        caps.add_arg("--headless=new")?;
    }
    if let Some(ref proxy) = cfg.proxy_url {
        if !proxy.trim().is_empty() {
            caps.add_arg(&format!("--proxy-server={}", proxy))?;
        }
    }
    if let Some(ref ua) = cfg.user_agent {
        if !ua.trim().is_empty() {
            caps.add_arg(&format!("--user-agent={}", ua))?;
        }
    }
    caps.add_arg("--no-sandbox")?;
    caps.add_arg("--disable-dev-shm-usage")?;

    let driver = WebDriver::new(&cfg.url, caps).await?;
    driver
        .set_page_load_timeout(Duration::from_secs(cfg.page_load_timeout_secs))
        .await?;
    driver
        .set_implicit_wait_timeout(Duration::from_secs(cfg.implicit_wait_secs))
        .await?;

    Ok(driver)
}

pub async fn close_driver(driver: WebDriver) {
    if let Err(err) = driver.quit().await {
        tracing::warn!("Failed to close WebDriver cleanly: {}", err);
    }
}
