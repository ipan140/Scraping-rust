use crate::model::ScrapedItem;
use crate::scenario::model::{Scenario, ScrapeRun, ScrapedItemRow};
use sqlx::PgPool;
use uuid::Uuid;

pub async fn list_scenarios(pool: &PgPool, user_id: &str) -> Result<Vec<Scenario>, sqlx::Error> {
    sqlx::query_as::<_, Scenario>(
        "SELECT id, user_id, name, app_type, start_url, config_json, created_at FROM scenarios WHERE user_id = $1 ORDER BY created_at DESC",
    )
    .bind(user_id)
    .fetch_all(pool)
    .await
}

pub async fn find_scenario(
    pool: &PgPool,
    id: &str,
    user_id: &str,
) -> Result<Option<Scenario>, sqlx::Error> {
    sqlx::query_as::<_, Scenario>(
        "SELECT id, user_id, name, app_type, start_url, config_json, created_at FROM scenarios WHERE id = $1 AND user_id = $2",
    )
    .bind(id)
    .bind(user_id)
    .fetch_optional(pool)
    .await
}

pub async fn create_scenario(pool: &PgPool, s: &Scenario) -> Result<(), sqlx::Error> {
    sqlx::query(
        "INSERT INTO scenarios (id, user_id, name, app_type, start_url, config_json, created_at) VALUES ($1, $2, $3, $4, $5, $6, $7)",
    )
    .bind(&s.id)
    .bind(&s.user_id)
    .bind(&s.name)
    .bind(&s.app_type)
    .bind(&s.start_url)
    .bind(&s.config_json)
    .bind(&s.created_at)
    .execute(pool)
    .await?;
    Ok(())
}

pub async fn delete_scenario(pool: &PgPool, id: &str, user_id: &str) -> Result<u64, sqlx::Error> {
    let res = sqlx::query("DELETE FROM scenarios WHERE id = $1 AND user_id = $2")
        .bind(id)
        .bind(user_id)
        .execute(pool)
        .await?;
    Ok(res.rows_affected())
}

pub async fn update_scenario(
    pool: &PgPool,
    id: &str,
    user_id: &str,
    name: &str,
    app_type: &str,
    start_url: &str,
    config_json: &str,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "UPDATE scenarios SET name = $1, app_type = $2, start_url = $3, config_json = $4 WHERE id = $5 AND user_id = $6",
    )
    .bind(name)
    .bind(app_type)
    .bind(start_url)
    .bind(config_json)
    .bind(id)
    .bind(user_id)
    .execute(pool)
    .await?;
    Ok(())
}

pub async fn create_run(pool: &PgPool, run: &ScrapeRun) -> Result<(), sqlx::Error> {
    sqlx::query(
        "INSERT INTO scrape_runs (id, scenario_id, user_id, status, total_items, started_at) VALUES ($1, $2, $3, $4, $5, $6)",
    )
    .bind(&run.id)
    .bind(&run.scenario_id)
    .bind(&run.user_id)
    .bind(&run.status)
    .bind(run.total_items)
    .bind(&run.started_at)
    .execute(pool)
    .await?;
    Ok(())
}

pub async fn update_run_completed(
    pool: &PgPool,
    run_id: &str,
    total_items: i32,
    result_json: &str,
    finished_at: &str,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "UPDATE scrape_runs SET status = 'completed', total_items = $1, result_json = $2, finished_at = $3 WHERE id = $4",
    )
    .bind(total_items)
    .bind(result_json)
    .bind(finished_at)
    .bind(run_id)
    .execute(pool)
    .await?;
    Ok(())
}

pub async fn update_run_failed(
    pool: &PgPool,
    run_id: &str,
    error_message: &str,
    finished_at: &str,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "UPDATE scrape_runs SET status = 'failed', error_message = $1, finished_at = $2 WHERE id = $3",
    )
    .bind(error_message)
    .bind(finished_at)
    .bind(run_id)
    .execute(pool)
    .await?;
    Ok(())
}

pub async fn find_run(
    pool: &PgPool,
    run_id: &str,
    user_id: &str,
) -> Result<Option<ScrapeRun>, sqlx::Error> {
    sqlx::query_as::<_, ScrapeRun>(
        "SELECT id, scenario_id, user_id, status, total_items, result_json, error_message, started_at, finished_at FROM scrape_runs WHERE id = $1 AND user_id = $2",
    )
    .bind(run_id)
    .bind(user_id)
    .fetch_optional(pool)
    .await
}

pub async fn list_runs(
    pool: &PgPool,
    user_id: &str,
    status: Option<&str>,
    limit: i64,
    offset: i64,
) -> Result<Vec<ScrapeRun>, sqlx::Error> {
    if let Some(st) = status {
        sqlx::query_as::<_, ScrapeRun>(
            "SELECT id, scenario_id, user_id, status, total_items, result_json, error_message, started_at, finished_at FROM scrape_runs WHERE user_id = $1 AND status = $2 ORDER BY started_at DESC LIMIT $3 OFFSET $4",
        )
        .bind(user_id)
        .bind(st)
        .bind(limit)
        .bind(offset)
        .fetch_all(pool)
        .await
    } else {
        sqlx::query_as::<_, ScrapeRun>(
            "SELECT id, scenario_id, user_id, status, total_items, result_json, error_message, started_at, finished_at FROM scrape_runs WHERE user_id = $1 ORDER BY started_at DESC LIMIT $2 OFFSET $3",
        )
        .bind(user_id)
        .bind(limit)
        .bind(offset)
        .fetch_all(pool)
        .await
    }
}

pub async fn count_scenarios(pool: &PgPool, user_id: &str) -> Result<i64, sqlx::Error> {
    let (count,): (i64,) = sqlx::query_as("SELECT COUNT(*) FROM scenarios WHERE user_id = $1")
        .bind(user_id)
        .fetch_one(pool)
        .await?;
    Ok(count)
}

pub async fn count_runs_by_status(
    pool: &PgPool,
    user_id: &str,
    status: Option<&str>,
) -> Result<i64, sqlx::Error> {
    if let Some(st) = status {
        let (count,): (i64,) =
            sqlx::query_as("SELECT COUNT(*) FROM scrape_runs WHERE user_id = $1 AND status = $2")
                .bind(user_id)
                .bind(st)
                .fetch_one(pool)
                .await?;
        Ok(count)
    } else {
        let (count,): (i64,) =
            sqlx::query_as("SELECT COUNT(*) FROM scrape_runs WHERE user_id = $1")
                .bind(user_id)
                .fetch_one(pool)
                .await?;
        Ok(count)
    }
}

pub async fn insert_scraped_items(
    pool: &PgPool,
    run_id: &str,
    scenario_id: &str,
    user_id: &str,
    app_type: &str,
    items: &[ScrapedItem],
) -> Result<(), sqlx::Error> {
    for item in items {
        // Deduplication & price-change check: skip if same scenario + title + price already exists
        let existing: Option<(Option<String>,)> = sqlx::query_as(
            "SELECT price FROM scraped_items WHERE scenario_id = $1 AND title = $2 ORDER BY scraped_at DESC LIMIT 1",
        )
        .bind(scenario_id)
        .bind(&item.title)
        .fetch_optional(pool)
        .await?;

        if let Some((prev_price,)) = existing {
            if prev_price == item.price {
                continue;
            }
        }

        let attrs_json = serde_json::to_string(&item.attributes).unwrap_or_else(|_| "{}".to_string());
        sqlx::query(
            "INSERT INTO scraped_items (id, run_id, scenario_id, user_id, app_type, category, title, price, url, attributes_json, scraped_at) VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11)",
        )
        .bind(Uuid::new_v4().to_string())
        .bind(run_id)
        .bind(scenario_id)
        .bind(user_id)
        .bind(app_type)
        .bind(&item.category)
        .bind(&item.title)
        .bind(&item.price)
        .bind(&item.url)
        .bind(attrs_json)
        .bind(item.scraped_at.to_rfc3339())
        .execute(pool)
        .await?;
    }
    Ok(())
}

pub async fn list_scraped_items(
    pool: &PgPool,
    user_id: &str,
    app_type: Option<&str>,
    scenario_id: Option<&str>,
    run_id: Option<&str>,
    q: Option<&str>,
    limit: i64,
    offset: i64,
) -> Result<Vec<ScrapedItemRow>, sqlx::Error> {
    let pattern = q.map(|s| format!("%{}%", s));
    sqlx::query_as::<_, ScrapedItemRow>(
        "SELECT id, run_id, scenario_id, user_id, app_type, category, title, price, url, attributes_json, scraped_at \
         FROM scraped_items \
         WHERE user_id = $1 \
         AND ($2::TEXT IS NULL OR app_type = $2) \
         AND ($3::TEXT IS NULL OR scenario_id = $3) \
         AND ($4::TEXT IS NULL OR run_id = $4) \
         AND ($5::TEXT IS NULL OR title ILIKE $5 OR attributes_json ILIKE $5) \
         ORDER BY scraped_at DESC LIMIT $6 OFFSET $7",
    )
    .bind(user_id)
    .bind(app_type)
    .bind(scenario_id)
    .bind(run_id)
    .bind(pattern)
    .bind(limit)
    .bind(offset)
    .fetch_all(pool)
    .await
}

pub async fn delete_run(pool: &PgPool, run_id: &str, user_id: &str) -> Result<u64, sqlx::Error> {
    let res = sqlx::query("DELETE FROM scrape_runs WHERE id = $1 AND user_id = $2")
        .bind(run_id)
        .bind(user_id)
        .execute(pool)
        .await?;
    Ok(res.rows_affected())
}
