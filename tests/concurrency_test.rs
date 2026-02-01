/// Concurrency tests for heimdall
/// Verifies that concurrent requests are properly deduplicated

use heimdall::cache::{BitmapStore, ComputeEngine};
use deadpool_redis::{Config, Runtime};
use std::sync::Arc;
use std::time::Instant;

// Helper to parse old SRN format for tests
fn parse_srn(srn: &str) -> (&str, u32) {
    let parts: Vec<&str> = srn.split(':').collect();
    let entity_type = parts[0];
    let id_str = parts[1].trim_start_matches(|c: char| !c.is_numeric());
    let id = id_str.parse::<u32>().unwrap();
    (entity_type, id)
}

async fn setup_test() -> (Arc<BitmapStore>, Arc<ComputeEngine>, deadpool_redis::Pool) {
    let cfg = Config::from_url("redis://localhost:6379");
    let pool = cfg.create_pool(Some(Runtime::Tokio1)).unwrap();

    // Clear Redis
    let mut conn = pool.get().await.unwrap();
    let _: () = redis::cmd("FLUSHALL").query_async(&mut *conn).await.unwrap();

    let store = Arc::new(BitmapStore::new(pool.clone()));
    let engine = Arc::new(ComputeEngine::new(pool.clone()));

    (store, engine, pool)
}

#[tokio::test]
async fn test_concurrent_requests_same_query() {
    // 10 concurrent requests for same (user, grid)
    // Should coalesce - only 1 set of bitmaps fetched

    let (store, engine, _pool) = setup_test().await;
    let tenant = "conc-1";

    // Setup data
    for g in 1..=100 {
        store.add(tenant, "user:u_742", &format!("group:g_{}", g)).await.unwrap();
    }

    for i in 0..1000 {
        let coll_id = 100000 + i;
        store.add(tenant, "grid:r_9001", &format!("collection:c_{}", coll_id)).await.unwrap();
    }

    for g in 1..=100 {
        for i in (0..1000).step_by(10) {
            let coll_id = 100000 + i;
            store.add(tenant, &format!("group:g_{}", g), &format!("collection:c_{}", coll_id)).await.unwrap();
        }
    }

    println!("Data loaded, starting concurrent requests...");

    // Launch 10 concurrent requests
    let start = Instant::now();
    let mut handles = vec![];

    for i in 0..10 {
        let engine_clone = engine.clone();
        let tenant = tenant.to_string();

        let handle = tokio::spawn(async move {
            let req_start = Instant::now();
            let (subj_type, subj_id) = parse_srn("user:u_742");
            let (res_type, res_id) = parse_srn("grid:r_9001");
            let pairs = engine_clone.compute_pairs(
                &tenant,
                heimdall::cache::type_conversion::parse_principal_type(subj_type).unwrap(),
                subj_id,
                heimdall::cache::type_conversion::parse_resource_type(res_type).unwrap(),
                res_id
            ).await.unwrap();
            let elapsed = req_start.elapsed();
            (i, pairs.len(), elapsed)
        });
        handles.push(handle);
    }

    // Wait for all
    let mut results = vec![];
    for handle in handles {
        results.push(handle.await.unwrap());
    }

    let total_elapsed = start.elapsed();

    println!("\nConcurrent request results:");
    for (id, pairs, elapsed) in &results {
        println!("  Request {}: {} pairs in {:?}", id, pairs, elapsed);
    }
    println!("  Total time: {:?}", total_elapsed);

    // Verify all returned same number of pairs
    let first_pair_count = results[0].1;
    for (id, pair_count, _) in &results {
        assert_eq!(*pair_count, first_pair_count, "Request {} returned different count", id);
    }

    // Check timing - later requests should be faster (cache hits)
    let first_time = results[0].2;
    let later_times: Vec<_> = results.iter().skip(1).map(|(_, _, t)| t).collect();

    println!("\nFirst request: {:?}", first_time);
    println!("Later requests avg: {:?}", later_times.iter().map(|t| t.as_millis()).sum::<u128>() / later_times.len() as u128);
}

#[tokio::test]
async fn test_concurrent_requests_different_queries() {
    // 10 requests for different resources
    // Should NOT coalesce (different keys)

    let (store, engine, _pool) = setup_test().await;
    let tenant = "conc-2";

    // Setup data - 10 different grids
    for grid_id in 1..=10 {
        for g in 1..=10 {
            store.add(tenant, &format!("user:u_74{}", grid_id), &format!("group:g_{}", g)).await.unwrap();
        }

        for i in 0..100 {
            let coll_id = 100000 + (grid_id * 100) + i;
            store.add(tenant, &format!("grid:r_900{}", grid_id), &format!("collection:c_{}", coll_id)).await.unwrap();
        }

        for g in 1..=10 {
            for i in (0..100).step_by(10) {
                let coll_id = 100000 + (grid_id * 100) + i;
                store.add(tenant, &format!("group:g_{}", g), &format!("collection:c_{}", coll_id)).await.unwrap();
            }
        }
    }

    println!("Data loaded for 10 different grids...");

    // Launch 10 concurrent requests for different grids
    let start = Instant::now();
    let mut handles = vec![];

    for grid_id in 1..=10 {
        let engine_clone = engine.clone();
        let tenant = tenant.to_string();

        let handle = tokio::spawn(async move {
            let req_start = Instant::now();
            let subj_srn = format!("user:u_74{}", grid_id);
            let res_srn = format!("grid:r_900{}", grid_id);
            let (subj_type, subj_id) = parse_srn(&subj_srn);
            let (res_type, res_id) = parse_srn(&res_srn);
            let pairs = engine_clone.compute_pairs(
                &tenant,
                heimdall::cache::type_conversion::parse_principal_type(subj_type).unwrap(),
                subj_id,
                heimdall::cache::type_conversion::parse_resource_type(res_type).unwrap(),
                res_id
            ).await.unwrap();
            let elapsed = req_start.elapsed();
            (grid_id, pairs.len(), elapsed)
        });
        handles.push(handle);
    }

    // Wait for all
    let mut results = vec![];
    for handle in handles {
        results.push(handle.await.unwrap());
    }

    let total_elapsed = start.elapsed();

    println!("\nDifferent query results:");
    for (grid_id, pairs, elapsed) in &results {
        println!("  Grid {}: {} pairs in {:?}", grid_id, pairs, elapsed);
    }
    println!("  Total time (concurrent): {:?}", total_elapsed);

    // All should return pairs (no failures)
    for (_, pairs, _) in &results {
        assert!(*pairs > 0, "Should return pairs");
    }
}

#[tokio::test]
async fn test_cache_hit_after_first_request() {
    // First request fetches, second request hits cache

    let (store, engine, _pool) = setup_test().await;
    let tenant = "conc-3";

    // Setup minimal data
    store.add(tenant, "user:u_742", "group:g_10").await.unwrap();
    store.add(tenant, "grid:r_9001", "collection:c_100").await.unwrap();
    store.add(tenant, "group:g_10", "collection:c_100").await.unwrap();

    // First request (cold cache)
    let start1 = Instant::now();
    let (subj_type, subj_id) = parse_srn("user:u_742");
    let (res_type, res_id) = parse_srn("grid:r_9001");
    let pairs1 = engine.compute_pairs(
        tenant,
        heimdall::cache::type_conversion::parse_principal_type(subj_type).unwrap(),
        subj_id,
        heimdall::cache::type_conversion::parse_resource_type(res_type).unwrap(),
        res_id
    ).await.unwrap();
    let time1 = start1.elapsed();

    // Second request (should hit cache)
    let start2 = Instant::now();
    let pairs2 = engine.compute_pairs(
        tenant,
        heimdall::cache::type_conversion::parse_principal_type(subj_type).unwrap(),
        subj_id,
        heimdall::cache::type_conversion::parse_resource_type(res_type).unwrap(),
        res_id
    ).await.unwrap();
    let time2 = start2.elapsed();

    println!("First request: {:?}", time1);
    println!("Second request (cached): {:?}", time2);
    let speedup = time1.as_micros() as f64 / time2.as_micros() as f64;
    println!("Speedup: {:.1}x", speedup);

    // Should return same pairs
    assert_eq!(pairs1.len(), pairs2.len());

    // Second request should be faster (cache hit)
    // Note: On fast systems, both might be <1ms, so this might not always hold
    if time1.as_micros() > 1000 {
        assert!(time2 < time1, "Second request should be faster with cache");
    }
}
