use crate::config::model::CategoryConfig;
use crate::error::Result;
use crate::model::ScrapedItem;
use chrono::Utc;
use std::collections::HashMap;
use thirtyfour::prelude::*;

pub async fn parse_items(
    containers: &[WebElement],
    category: &CategoryConfig,
) -> Result<Vec<ScrapedItem>> {
    let mut items = Vec::with_capacity(containers.len());

    for container in containers {
        let title = match container.find(By::Css(&category.selectors.title)).await {
            Ok(el) => el.text().await.unwrap_or_default().trim().to_string(),
            Err(_) => continue,
        };

        if title.is_empty() {
            continue;
        }

        let price = if let Some(ref price_sel) = category.selectors.price {
            match container.find(By::Css(price_sel)).await {
                Ok(el) => Some(el.text().await.unwrap_or_default().trim().to_string()),
                Err(_) => None,
            }
        } else {
            None
        };

        let url = if let Some(ref url_sel) = category.selectors.url {
            match container.find(By::Css(url_sel)).await {
                Ok(el) => el.attr("href").await.ok().flatten(),
                Err(_) => None,
            }
        } else {
            None
        };

        let mut attributes = HashMap::new();
        for (attr_name, attr_sel) in &category.dynamic_attributes {
            if let Ok(el) = container.find(By::Css(attr_sel)).await {
                if let Ok(val) = el.text().await {
                    let trimmed = val.trim().to_string();
                    if !trimmed.is_empty() {
                        attributes.insert(attr_name.clone(), trimmed);
                    }
                }
            }
        }

        items.push(ScrapedItem {
            category: category.name.clone(),
            title,
            price,
            url,
            attributes,
            scraped_at: Utc::now(),
        });
    }

    Ok(items)
}
