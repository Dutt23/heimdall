/// Manual verification of large authorization requests
///
/// Run with: cargo run --example verify_large_request --release
///
/// This loads a large dataset and verifies query correctness with detailed stats

use heimdall::cache::{BitmapStore, ComputeEngine};
use heimdall::{PrincipalType, ResourceType};
use deadpool_redis::{Config, Runtime};
use std::collections::{HashMap, HashSet};
use std::time::Instant;
use rand::SeedableRng;
use rand::seq::SliceRandom;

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
    println!("MANUAL VERIFICATION - LARGE AUTHORIZATION REQUEST");
    println!("═══════════════════════════════════════════════════════════\n");

    // Setup
    let cfg = Config::from_url("redis://localhost:6379");
    let pool = cfg.create_pool(Some(Runtime::Tokio1)).unwrap();

    // Clear Redis
    println!("🧹 Clearing Redis...");
    let mut conn = pool.get().await.unwrap();
    let _: () = redis::cmd("FLUSHALL").query_async(&mut *conn).await.unwrap();
    drop(conn);
    println!();

    let store = BitmapStore::new(pool.clone());
    let engine = ComputeEngine::new(pool.clone());

    // Configuration (matching benchmark_large)
    let tenant = "verify-large";
    let num_groups = 500u32;
    let num_collections = 5000u32;
    let user_id = 742u32;
    let grid_id = 9001u32;

    println!("📊 Configuration:");
    println!("   Groups: {}", num_groups);
    println!("   Collections: {}", num_collections);
    println!("   User: {} (in first 50 groups)", user_id);
    println!("   Grid: {}", grid_id);
    println!();

    // Load data
    println!("🚀 Loading test data...");
    let load_start = Instant::now();

    let mut rng = rand::rngs::StdRng::seed_from_u64(42);

    // User in first 50 groups
    let user_groups: Vec<u32> = (1..=50).collect();
    println!("   1. User memberships: {} groups", user_groups.len());

    for g in &user_groups {
        store.add(tenant, &format!("user:u_{}", user_id), &format!("group:g_{}", g))
            .await.unwrap();
    }

    // Grid → Collections
    println!("   2. Grid → collections: {}", num_collections);
    for i in 0..num_collections {
        let coll_id = 100_000 + i;
        store.add(tenant, &format!("grid:r_{}", grid_id), &format!("collection:c_{}", coll_id))
            .await.unwrap();
    }

    // Group grants on collections (5% coverage = 25 groups per collection)
    println!("   3. Group → collection grants (5% coverage)...");
    let mut expected_collections = 0;
    let mut collection_grants: HashMap<u32, Vec<u32>> = HashMap::new();

    let grant_pct = 5;
    let groups_per_collection = num_groups * grant_pct / 100;

    for coll_id in 100_000..(100_000 + num_collections) {
        let mut all_groups: Vec<u32> = (1..=num_groups).collect();
        all_groups.shuffle(&mut rng);
        let granted_groups: Vec<u32> = all_groups.into_iter().take(groups_per_collection as usize).collect();

        for g in &granted_groups {
            store.add(tenant, &format!("group:g_{}", g), &format!("collection:c_{}", coll_id))
                .await.unwrap();

            collection_grants.entry(coll_id).or_insert_with(Vec::new).push(*g);

            if user_groups.contains(g) {
                expected_collections += 1;
            }
        }
    }

    let load_elapsed = load_start.elapsed();
    println!("   ✅ Loaded in {:.2}s", load_elapsed.as_secs_f64());
    println!();

    // Expected results
    println!("📊 Expected Results:");
    println!("   Collection pairs: {}", expected_collections);
    println!("   (User is in {} groups, {} get grants per collection)",
        user_groups.len(), groups_per_collection);
    println!();

    // Wait for Redis to settle
    tokio::time::sleep(tokio::time::Duration::from_millis(500)).await;

    // Run query
    println!("🔍 Running authorization query...");
    println!("   Query: Can user:{} access grid:{}?", user_id, grid_id);
    println!();

    let query_start = Instant::now();
    let pairs = engine.compute_pairs(
        tenant,
        PrincipalType::User,
        user_id,
        ResourceType::Grid,
        grid_id
    ).await.unwrap();
    let query_elapsed = query_start.elapsed();

    // Analyze results
    println!("⏱️  Query time: {:.0}ms", query_elapsed.as_millis());
    println!();

    // Count by type
    let mut by_type: HashMap<String, usize> = HashMap::new();
    for pair in &pairs {
        *by_type.entry(pair.scope_type.to_string()).or_insert(0) += 1;
    }

    println!("📊 Results:");
    println!("   Collections: {}", by_type.get("collection").unwrap_or(&0));
    println!("   TOTAL: {}", pairs.len());
    println!();

    // Verify correctness
    println!("🔍 Verification:");
    let mut all_correct = true;

    // Check count
    if pairs.len() == expected_collections {
        println!("   ✅ Pair count: {} (expected {})", pairs.len(), expected_collections);
    } else {
        println!("   ❌ Pair count: {} (expected {})", pairs.len(), expected_collections);
        all_correct = false;
    }

    // Verify all pairs are for user's groups
    let user_groups_set: HashSet<u32> = user_groups.iter().cloned().collect();
    let mut invalid_groups = Vec::new();

    for pair in &pairs {
        if pair.principal_type == "group" && !user_groups_set.contains(&pair.principal_id) {
            invalid_groups.push(pair.principal_id);
        }
    }

    if invalid_groups.is_empty() {
        println!("   ✅ All pairs are for user's groups");
    } else {
        println!("   ❌ Found {} pairs for groups user is NOT in!", invalid_groups.len());
        println!("      Invalid groups: {:?}", &invalid_groups[..invalid_groups.len().min(10)]);
        all_correct = false;
    }

    // Verify each pair corresponds to an actual grant
    println!();
    println!("🔍 Deep verification (checking each pair)...");
    let mut verified = 0;
    let mut errors = 0;

    for pair in &pairs {
        let coll_id = pair.scope_id;
        let group_id = pair.principal_id;

        if let Some(grants) = collection_grants.get(&coll_id) {
            if grants.contains(&group_id) {
                verified += 1;
            } else {
                errors += 1;
                if errors <= 5 {
                    println!("   ❌ Invalid pair: group:{} → collection:{} (no grant exists)",
                        group_id, coll_id);
                }
            }
        } else {
            errors += 1;
            if errors <= 5 {
                println!("   ❌ Invalid pair: collection:{} not in grid", coll_id);
            }
        }
    }

    if errors == 0 {
        println!("   ✅ All {} pairs verified against grants", verified);
    } else {
        println!("   ❌ Found {} invalid pairs (showing first 5)", errors);
        all_correct = false;
    }

    println!();
    println!("═══════════════════════════════════════════════════════════");

    if all_correct {
        println!("✅ ALL CHECKS PASSED - Results are CORRECT!");
    } else {
        println!("❌ VERIFICATION FAILED - Results are INCORRECT!");
    }

    println!("═══════════════════════════════════════════════════════════");
}
