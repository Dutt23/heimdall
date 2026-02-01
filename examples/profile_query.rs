/// Detailed profiling of query execution
///
/// Run with: cargo run --example profile_query --release

use heimdall::cache::{BitmapStore, ComputeEngine};
use heimdall::{PrincipalType, ResourceType};
use deadpool_redis::{Config, Runtime};
use std::time::Instant;

#[tokio::main]
async fn main() {
    // Initialize tracing to see detailed logs
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::from_default_env()
                .add_directive("heimdall=info".parse().unwrap())
        )
        .init();

    println!("═══════════════════════════════════════════════════════════");
    println!("DETAILED QUERY PROFILING");
    println!("═══════════════════════════════════════════════════════════\n");

    // Setup
    let cfg = Config::from_url("redis://localhost:6379");
    let pool = cfg.create_pool(Some(Runtime::Tokio1)).unwrap();
    let mut conn = pool.get().await.unwrap();

    // Clear and setup small test data
    println!("📊 Setting up test data...");
    let _: () = redis::cmd("FLUSHALL").query_async(&mut *conn).await.unwrap();
    drop(conn);

    let store = BitmapStore::new(pool.clone());
    let tenant = "profile-test";

    // Small dataset for profiling
    let setup_start = Instant::now();

    // User in 10 groups
    for g in 1..=10 {
        store.add(tenant, "user:u_742", &format!("group:g_{}", g)).await.unwrap();
    }

    // Grid with 100 collections
    for i in 0..100 {
        let coll_id = 100_000 + i;
        store.add(tenant, "grid:r_9001", &format!("collection:c_{}", coll_id)).await.unwrap();
    }

    // Each collection has 5 group grants (50% of collections have each group)
    for coll_id in 100_000..100_100 {
        for g in 1..=5 {
            store.add(tenant, &format!("group:g_{}", g), &format!("collection:c_{}", coll_id)).await.unwrap();
        }
    }

    println!("   Setup time: {:?}\n", setup_start.elapsed());

    // Wait for Redis
    tokio::time::sleep(tokio::time::Duration::from_millis(100)).await;

    println!("🔍 Running profiled query...\n");

    // Create engine
    let engine = ComputeEngine::new(pool.clone());

    // COLD CACHE - First query
    println!("1️⃣  COLD CACHE (first query):");
    let cold_start = Instant::now();

    let pairs = engine.compute_pairs(
        tenant,
        PrincipalType::User,
        742,
        ResourceType::Grid,
        9001
    ).await.unwrap();

    let cold_total = cold_start.elapsed();
    println!("   Total: {:?}", cold_total);
    println!("   Pairs: {}\n", pairs.len());

    // WARM CACHE - Second query (should hit Moka cache)
    println!("2️⃣  WARM CACHE (cached query):");
    let warm_start = Instant::now();

    let pairs2 = engine.compute_pairs(
        tenant,
        PrincipalType::User,
        742,
        ResourceType::Grid,
        9001
    ).await.unwrap();

    let warm_total = warm_start.elapsed();
    println!("   Total: {:?}", warm_total);
    println!("   Pairs: {}", pairs2.len());
    println!("   Speedup: {:.1}x\n", cold_total.as_micros() as f64 / warm_total.as_micros() as f64);

    // Breakdown analysis
    println!("📊 Performance Analysis:");
    println!("   Cold cache: {:?}", cold_total);
    println!("   Warm cache: {:?}", warm_total);

    let cache_benefit_pct = (1.0 - warm_total.as_micros() as f64 / cold_total.as_micros() as f64) * 100.0;
    println!("   Cache benefit: {:.1}%\n", cache_benefit_pct);

    // Now let's profile with tracing enabled
    println!("3️⃣  WITH TRACING (to see internal breakdown):");
    println!("   Run with: RUST_LOG=heimdall=info cargo run --example profile_query --release\n");

    println!("═══════════════════════════════════════════════════════════");
}
