/// Manual verification of complex authorization structure
///
/// Run with: cargo run --example manual_verify_complex --release
///
/// This sets up a specific complex scenario and shows exactly what pairs
/// should be returned, so you can manually verify correctness.

use heimdall::cache::{BitmapStore, ComputeEngine};
use heimdall::{PrincipalType, ResourceType};
use deadpool_redis::{Config, Runtime};
use std::time::Instant;

#[tokio::main]
async fn main() {
    // Initialize tracing
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::from_default_env()
                .add_directive("heimdall=info".parse().unwrap())
        )
        .init();

    println!("═══════════════════════════════════════════════════════════");
    println!("MANUAL VERIFICATION - COMPLEX AUTHORIZATION");
    println!("═══════════════════════════════════════════════════════════\n");

    // Setup
    let cfg = Config::from_url("redis://localhost:6379");
    let pool = cfg.create_pool(Some(Runtime::Tokio1)).unwrap();

    // Clear Redis
    println!("🧹 Clearing Redis...\n");
    let mut conn = pool.get().await.unwrap();
    let _: () = redis::cmd("FLUSHALL").query_async(&mut *conn).await.unwrap();
    drop(conn);

    let store = BitmapStore::new(pool.clone());
    let engine = ComputeEngine::new(pool.clone());
    let tenant = "verify";

    println!("📊 Setting up complex structure...\n");
    println!("Principals:");
    println!("  user:100 → [group:1, group:2]  (NOT in group:3)\n");

    println!("Resources:");
    println!("  grid:1000");
    println!("    ├─ collection:10 (in workspace:200)");
    println!("    ├─ collection:11 (in workspace:200)");
    println!("    ├─ collection:12 (in workspace:201)");
    println!("    └─ collection:13");
    println!("  workspace:200 → portfolio:500");
    println!("  workspace:201 → portfolio:500\n");

    println!("Grants:");
    println!("  group:1 → collection:10  ✅");
    println!("  group:1 → collection:11  ✅");
    println!("  group:2 → workspace:200  ✅");
    println!("  group:2 → collection:12  ✅");
    println!("  group:3 → portfolio:500  ❌ (user NOT in group:3)\n");

    // User memberships
    store.add(tenant, "user:u_100", "group:g_1").await.unwrap();
    store.add(tenant, "user:u_100", "group:g_2").await.unwrap();
    // Note: user:100 is NOT in group:3

    // Grid contains collections
    store.add(tenant, "grid:r_1000", "collection:c_10").await.unwrap();
    store.add(tenant, "grid:r_1000", "collection:c_11").await.unwrap();
    store.add(tenant, "grid:r_1000", "collection:c_12").await.unwrap();
    store.add(tenant, "grid:r_1000", "collection:c_13").await.unwrap();

    // Collection → Workspace containment
    store.add(tenant, "collection:c_10", "workspace:w_200").await.unwrap();
    store.add(tenant, "collection:c_11", "workspace:w_200").await.unwrap();
    store.add(tenant, "collection:c_12", "workspace:w_201").await.unwrap();

    // Workspace → Portfolio containment
    store.add(tenant, "workspace:w_200", "portfolio:p_500").await.unwrap();
    store.add(tenant, "workspace:w_201", "portfolio:p_500").await.unwrap();

    // Grants
    store.add(tenant, "group:g_1", "collection:c_10").await.unwrap();
    store.add(tenant, "group:g_1", "collection:c_11").await.unwrap();
    store.add(tenant, "group:g_2", "workspace:w_200").await.unwrap();
    store.add(tenant, "group:g_2", "collection:c_12").await.unwrap();
    store.add(tenant, "group:g_3", "portfolio:p_500").await.unwrap(); // User NOT in group:3!

    println!("✅ Data loaded\n");

    // Wait for Redis
    tokio::time::sleep(tokio::time::Duration::from_millis(100)).await;

    println!("═══════════════════════════════════════════════════════════");
    println!("EXPECTED RESULTS (Manual Calculation):");
    println!("═══════════════════════════════════════════════════════════\n");

    println!("Should return 4 pairs:");
    println!("  1. (group:1, collection, 10, transitive=true)");
    println!("  2. (group:1, collection, 11, transitive=true)");
    println!("  3. (group:2, collection, 12, transitive=true)");
    println!("  4. (group:2, workspace, 200, transitive=true)\n");
    println!("Note: ALL are transitive because they're found through grid→collection");
    println!("      expansion, not as direct grants on grid:1000 itself.\n");

    println!("Should NOT return:");
    println!("  ❌ user:100 direct grants (user has no direct grants)");
    println!("  ❌ group:3 grants (user not in group:3)");
    println!("  ❌ group:2 on collections 10,11 (only via workspace)");
    println!("  ❌ portfolio:500 (group:2 doesn't have portfolio grant)\n");

    println!("═══════════════════════════════════════════════════════════");
    println!("RUNNING QUERY...");
    println!("═══════════════════════════════════════════════════════════\n");

    let query_start = Instant::now();
    let pairs = engine.compute_pairs(
        tenant,
        PrincipalType::User,
        100,
        ResourceType::Grid,
        1000
    ).await.unwrap();
    let query_time = query_start.elapsed();

    println!("\n⏱️  Query time: {:?}\n", query_time);

    println!("═══════════════════════════════════════════════════════════");
    println!("ACTUAL RESULTS:");
    println!("═══════════════════════════════════════════════════════════\n");

    println!("Total pairs returned: {}\n", pairs.len());

    // Group by scope type
    let mut by_type = std::collections::HashMap::new();
    for pair in &pairs {
        by_type.entry(pair.scope_type).or_insert_with(Vec::new).push(pair);
    }

    for (scope_type, type_pairs) in &by_type {
        println!("{} ({} pairs):", scope_type, type_pairs.len());
        for pair in type_pairs {
            println!("  - principal:{}_{}  →  {}:{}  (transitive={})",
                pair.principal_type, pair.principal_id,
                pair.scope_type, pair.scope_id,
                pair.is_transitive
            );
        }
        println!();
    }

    println!("═══════════════════════════════════════════════════════════");
    println!("VERIFICATION:");
    println!("═══════════════════════════════════════════════════════════\n");

    // Expected pairs (all transitive because found through expansion, not direct grants on grid)
    let expected = vec![
        (1, "collection", 10, true),
        (1, "collection", 11, true),
        (2, "collection", 12, true),
        (2, "workspace", 200, true),
    ];

    let mut all_correct = true;

    for (principal_id, scope_type, scope_id, is_transitive) in &expected {
        let found = pairs.iter().any(|p|
            p.principal_id == *principal_id &&
            p.scope_type == *scope_type &&
            p.scope_id == *scope_id &&
            p.is_transitive == *is_transitive
        );

        if found {
            println!("✅ Found: (group:{}, {}, {}, transitive={})",
                principal_id, scope_type, scope_id, is_transitive);
        } else {
            println!("❌ MISSING: (group:{}, {}, {}, transitive={})",
                principal_id, scope_type, scope_id, is_transitive);
            all_correct = false;
        }
    }

    println!();

    // Check for unexpected pairs
    for pair in &pairs {
        let principal_id = pair.principal_id;
        let scope_type = pair.scope_type;
        let scope_id = pair.scope_id;
        let is_transitive = pair.is_transitive;

        let expected_pair = expected.iter().any(|(pid, st, sid, it)|
            *pid == principal_id &&
            *st == scope_type &&
            *sid == scope_id &&
            *it == is_transitive
        );

        if !expected_pair {
            println!("❌ UNEXPECTED: ({}:{}, {}, {}, transitive={})",
                pair.principal_type, principal_id,
                scope_type, scope_id, is_transitive);
            all_correct = false;
        }
    }

    println!();

    if pairs.len() != expected.len() {
        println!("❌ Count mismatch: Expected {} pairs, got {}", expected.len(), pairs.len());
        all_correct = false;
    }

    println!("═══════════════════════════════════════════════════════════");
    if all_correct {
        println!("✅ VERIFICATION PASSED - All pairs correct!");
    } else {
        println!("❌ VERIFICATION FAILED - See errors above");
    }
    println!("═══════════════════════════════════════════════════════════");
}
