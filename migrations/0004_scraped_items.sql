ALTER TABLE scenarios ADD COLUMN IF NOT EXISTS app_type TEXT NOT NULL DEFAULT 'general';

CREATE TABLE IF NOT EXISTS scraped_items (
    id TEXT PRIMARY KEY NOT NULL,
    run_id TEXT NOT NULL REFERENCES scrape_runs(id) ON DELETE CASCADE,
    scenario_id TEXT NOT NULL REFERENCES scenarios(id) ON DELETE CASCADE,
    user_id TEXT NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    app_type TEXT NOT NULL,
    category TEXT NOT NULL,
    title TEXT NOT NULL,
    price TEXT,
    url TEXT,
    attributes_json TEXT NOT NULL DEFAULT '{}',
    scraped_at TEXT NOT NULL
);
