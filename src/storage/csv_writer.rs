use crate::error::Result;
use crate::model::ScrapedItem;
use csv::Writer;
use std::collections::BTreeSet;
use std::fs;
use std::path::Path;

pub fn write_csv(items: &[ScrapedItem], output_dir: &str, filename: &str) -> Result<String> {
    fs::create_dir_all(output_dir)?;
    let path = Path::new(output_dir).join(filename);
    let mut wtr = Writer::from_path(&path)?;

    let mut attr_keys = BTreeSet::new();
    for item in items {
        for key in item.attributes.keys() {
            attr_keys.insert(key.clone());
        }
    }

    let mut headers = vec![
        "category".to_string(),
        "title".to_string(),
        "price".to_string(),
        "url".to_string(),
        "scraped_at".to_string(),
    ];
    headers.extend(attr_keys.iter().cloned());
    wtr.write_record(&headers)?;

    for item in items {
        let mut row = vec![
            item.category.clone(),
            item.title.clone(),
            item.price.clone().unwrap_or_default(),
            item.url.clone().unwrap_or_default(),
            item.scraped_at.to_rfc3339(),
        ];
        for key in &attr_keys {
            row.push(item.attributes.get(key).cloned().unwrap_or_default());
        }
        wtr.write_record(&row)?;
    }

    wtr.flush()?;
    Ok(path.display().to_string())
}
