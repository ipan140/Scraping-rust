use crate::error::Result;
use crate::model::ScrapedItem;
use std::fs::{self, File};
use std::io::{BufWriter, Write};
use std::path::Path;

pub fn write_json(items: &[ScrapedItem], output_dir: &str, filename: &str) -> Result<String> {
    fs::create_dir_all(output_dir)?;
    let path = Path::new(output_dir).join(filename);
    let file = File::create(&path)?;
    let writer = BufWriter::new(file);
    serde_json::to_writer_pretty(writer, items)?;
    Ok(path.display().to_string())
}

pub fn write_jsonl(items: &[ScrapedItem], output_dir: &str, filename: &str) -> Result<String> {
    fs::create_dir_all(output_dir)?;
    let path = Path::new(output_dir).join(filename);
    let file = File::create(&path)?;
    let mut writer = BufWriter::new(file);
    for item in items {
        let line = serde_json::to_string(item)?;
        writeln!(writer, "{}", line)?;
    }
    writer.flush()?;
    Ok(path.display().to_string())
}
