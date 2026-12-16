use crate::scenario::model::{Scenario, ScrapeRun};
use sqlx::PgPool;

pub async fn list_scenarios(pool: &PgPool, user_id: &str) -> Result<Vec<Scenario>, sqlx::Error> {
    sqlx::query_as::<_, Scenario>(
        "SELECT id, user_id, name, start_url, config_json, created_at FROM scenarios WHERE user_id = $1 ORDER BY created_at DESC",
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
        "SELECT id, user_id, name, start_url, config_json, created_at FROM scenarios WHERE id = $1 AND user_id = $2",
    )
    .bind(id)
    .bind(user_id)
    .fetch_optional(pool)
    .await
}

pub async fn create_scenario(pool: &PgPool, s: &Scenario) -> Result<(), sqlx::Error> {
    sqlx::query(
        "INSERT INTO scenarios (id, user_id, name, start_url, config_json, created_at) VALUES ($1, $2, $3, $4, $5, $6)",
    )
    .bind(&s.id)
    .bind(&s.user_id)
    .bind(&s.name)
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
    start_url: &str,
    config_json: &str,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "UPDATE scenarios SET name = $1, start_url = $2, config_json = $3 WHERE id = $4 AND user_id = $5",
    )
    .bind(name)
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
