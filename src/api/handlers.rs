use crate::cache::{BitmapStore, ComputeEngine};
use axum::{
    extract::State,
    http::StatusCode,
    response::IntoResponse,
    Json,
};
use std::sync::Arc;
use tracing::error;

#[derive(Clone)]
pub struct AppState {
    pub bitmap_store: Arc<BitmapStore>,
    pub compute_engine: Arc<ComputeEngine>,
    pub default_response_format: String,
    pub response_cache: Arc<moka::future::Cache<String, Arc<Vec<u8>>>>,
}

pub async fn health_check() -> impl IntoResponse {
    Json(serde_json::json!({"status": "ok"}))
}

pub async fn cache_stats(State(state): State<AppState>) -> Result<impl IntoResponse, AppError> {
    let mut conn = state.bitmap_store.pool.get().await?;
    let info: String = redis::cmd("INFO")
        .arg("memory")
        .arg("stats")
        .query_async(&mut conn)
        .await?;

    let mut stats = std::collections::HashMap::new();
    for line in info.lines() {
        if let Some((key, value)) = line.split_once(':') {
            let key = key.trim();
            if key.starts_with("used_memory")
                || key.starts_with("maxmemory")
                || key == "keyspace_hits"
                || key == "keyspace_misses"
            {
                stats.insert(key.to_string(), value.trim().to_string());
            }
        }
    }

    Ok(Json(serde_json::json!({ "redis_stats": stats })))
}

#[derive(Debug)]
pub struct AppError(anyhow::Error);

impl IntoResponse for AppError {
    fn into_response(self) -> axum::response::Response {
        error!("Error: {}", self.0);
        (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(serde_json::json!({"error": self.0.to_string()})),
        )
            .into_response()
    }
}

impl<E> From<E> for AppError
where
    E: Into<anyhow::Error>,
{
    fn from(err: E) -> Self {
        Self(err.into())
    }
}
