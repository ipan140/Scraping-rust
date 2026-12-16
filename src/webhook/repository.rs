use crate::webhook::model::Webhook;
use sqlx::PgPool;

pub async fn list_webhooks(pool: &PgPool, user_id: &str) -> Result<Vec<Webhook>, sqlx::Error> {
    sqlx::query_as::<_, Webhook>(
        "SELECT id, user_id, name, url, enabled, created_at FROM webhooks WHERE user_id = $1 ORDER BY created_at DESC",
    )
    .bind(user_id)
    .fetch_all(pool)
    .await
}

pub async fn list_enabled_webhooks(pool: &PgPool, user_id: &str) -> Result<Vec<Webhook>, sqlx::Error> {
    sqlx::query_as::<_, Webhook>(
        "SELECT id, user_id, name, url, enabled, created_at FROM webhooks WHERE user_id = $1 AND enabled = TRUE",
    )
    .bind(user_id)
    .fetch_all(pool)
    .await
}

pub async fn create_webhook(pool: &PgPool, w: &Webhook) -> Result<(), sqlx::Error> {
    sqlx::query(
        "INSERT INTO webhooks (id, user_id, name, url, enabled, created_at) VALUES ($1, $2, $3, $4, $5, $6)",
    )
    .bind(&w.id)
    .bind(&w.user_id)
    .bind(&w.name)
    .bind(&w.url)
    .bind(w.enabled)
    .bind(&w.created_at)
    .execute(pool)
    .await?;
    Ok(())
}

pub async fn delete_webhook(pool: &PgPool, id: &str, user_id: &str) -> Result<u64, sqlx::Error> {
    let res = sqlx::query("DELETE FROM webhooks WHERE id = $1 AND user_id = $2")
        .bind(id)
        .bind(user_id)
        .execute(pool)
        .await?;
    Ok(res.rows_affected())
}

pub async fn toggle_webhook(
    pool: &PgPool,
    id: &str,
    user_id: &str,
) -> Result<Option<Webhook>, sqlx::Error> {
    sqlx::query_as::<_, Webhook>(
        "UPDATE webhooks SET enabled = NOT enabled WHERE id = $1 AND user_id = $2 RETURNING id, user_id, name, url, enabled, created_at",
    )
    .bind(id)
    .bind(user_id)
    .fetch_optional(pool)
    .await
}

pub async fn update_webhook(
    pool: &PgPool,
    id: &str,
    user_id: &str,
    name: Option<&str>,
    url: Option<&str>,
) -> Result<Option<Webhook>, sqlx::Error> {
    sqlx::query_as::<_, Webhook>(
        "UPDATE webhooks SET name = COALESCE($1, name), url = COALESCE($2, url) WHERE id = $3 AND user_id = $4 RETURNING id, user_id, name, url, enabled, created_at",
    )
    .bind(name)
    .bind(url)
    .bind(id)
    .bind(user_id)
    .fetch_optional(pool)
    .await
}
