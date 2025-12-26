use authz_cache::{
    api::{health_check, cache_stats, add_bitmap_relationship, add_bitmap_batch, compute_pairs, AppState},
    cache::{BitmapStore, ComputeEngine},
    config::Config,
};
use axum::{routing::{get, post}, Router};
use deadpool_redis::{Config as RedisConfig, Runtime};
use std::sync::Arc;
use tower_http::{trace::TraceLayer, compression::CompressionLayer};
use tracing::info;

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(tracing_subscriber::EnvFilter::from_default_env())
        .init();

    info!("Starting authz-cache with chunked bitmaps");

    let config = Config::from_env()?;
    let redis_config = RedisConfig::from_url(&config.redis.url);
    let pool = redis_config.create_pool(Some(Runtime::Tokio1))?;

    // Test Redis connection
    {
        let mut conn = pool.get().await?;
        redis::cmd("PING").query_async::<_, String>(&mut conn).await?;
        info!("Redis connected");
    }

    let bitmap_store = Arc::new(BitmapStore::new(pool.clone()));
    let compute_engine = Arc::new(ComputeEngine::new(pool.clone()));

    let state = AppState {
        bitmap_store,
        compute_engine,
        default_response_format: config.server.default_response_format.clone(),
    };

    let app = Router::new()
        .route("/health", get(health_check))
        .route("/stats", get(cache_stats))
        .route("/bitmap/add", post(add_bitmap_relationship))
        .route("/bitmap/add-batch", post(add_bitmap_batch))
        .route("/compute-pairs", post(compute_pairs))
        .with_state(state)
        .layer(CompressionLayer::new())
        .layer(TraceLayer::new_for_http());

    let addr = format!("{}:{}", config.server.host, config.server.port);
    info!("Listening on {}", addr);

    let listener = tokio::net::TcpListener::bind(&addr).await?;
    axum::serve(listener, app).await?;

    Ok(())
}
