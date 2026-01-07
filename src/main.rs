use heimdall::{
    api::{health_check, cache_stats, add_bitmap_relationship, add_bitmap_batch, compute_pairs, AppState},
    cache::{BitmapStore, ComputeEngine},
    config::Config,
};
use axum::{routing::{get, post}, Router};
use deadpool_redis::{Config as RedisConfig, Runtime};
use std::{env, sync::Arc};
use tower_http::trace::TraceLayer;
use tracing::info;
use tracing_subscriber::{self, EnvFilter, layer::SubscriberExt, util::SubscriberInitExt};
fn main() -> anyhow::Result<()> {
    // tracing_subscriber::fmt()
    //     .with_env_filter(tracing_subscriber::EnvFilter::from_default_env())
    //     .init();

    // Load .env file
    dotenvy::dotenv().ok();

    // Read worker threads from env or default to # CPUs
    let worker_threads = env::var("TOKIO_WORKER_THREADS")
        .ok()
        .and_then(|s| s.parse::<usize>().ok())
        .unwrap_or_else(|| std::thread::available_parallelism().map(|n| n.get()).unwrap_or(14));

    // Build custom Tokio runtime with larger blocking threadpool
    // Default: max_blocking_threads = 512, but we increase for better concurrency
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(worker_threads)  // Async workers (from env or # CPUs)
        .max_blocking_threads(100)  // CPU-bound threadpool for serialization/bitmap ops
        .thread_keep_alive(std::time::Duration::from_secs(120))  // Keep threads alive during load
        .enable_all()
        .build()?;

    info!("Starting heimdall - the all-seeing authorization guardian (worker threads: {}, blocking threads: 100)", worker_threads);

    runtime.block_on(async_main())?;
    Ok(())
}

async fn async_main() -> anyhow::Result<()> {

    let config = Config::from_env()?;
    tracing_subscriber::registry()
        .with(EnvFilter::from_default_env()) // Default to INFO level
        .with(tracing_subscriber::fmt::layer())
        .try_init()?;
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

    // Response cache for pre-serialized responses
    // SHORT TTL (5ms) - only for request coalescing, not long-term caching
    // Why: Hard to invalidate when grants change (don't know which cached responses are affected)
    // Bitmap cache (longer TTL) is easy to invalidate with exact keys
    let response_cache = Arc::new(
        moka::future::Cache::builder()
            .max_capacity(10000)  // High capacity for thundering herd
            .time_to_live(std::time::Duration::from_millis(5))  // 5ms TTL - just for coalescing
            .build()
    );

    info!("Response cache initialized (max: 10K entries, TTL: 5ms - request coalescing only)");

    let state = AppState {
        bitmap_store,
        compute_engine,
        default_response_format: config.server.default_response_format.clone(),
        response_cache,
    };

    let app = Router::new()
        .route("/health", get(health_check))
        .route("/stats", get(cache_stats))
        .route("/bitmap/add", post(add_bitmap_relationship))
        .route("/bitmap/add-batch", post(add_bitmap_batch))
        .route("/compute-pairs", post(compute_pairs))
        .with_state(state)
        // .layer(CompressionLayer::new())  // Disabled: MessagePack is already compressed
        .layer(TraceLayer::new_for_http());

    let addr = format!("{}:{}", config.server.host, config.server.port);
    info!("Listening on {}", addr);

    let listener = tokio::net::TcpListener::bind(&addr).await?;
    axum::serve(listener, app).await?;

    Ok(())
}
