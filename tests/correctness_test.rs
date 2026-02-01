/// Correctness tests for heimdall
/// Verifies that compute_pairs returns correct results for various scenarios

use heimdall::cache::{BitmapStore, ComputeEngine};
use deadpool_redis::{Config, Runtime};
use std::sync::atomic::{AtomicU32, Ordering};

// Global counter for unique test tenants (prevents test interference)
static TEST_TENANT_COUNTER: AtomicU32 = AtomicU32::new(1);

async fn setup_test_redis() -> deadpool_redis::Pool {
    let cfg = Config::from_url("redis://localhost:6379");
    cfg.create_pool(Some(Runtime::Tokio1)).unwrap()
}

async fn clear_redis(pool: &deadpool_redis::Pool) {
    let mut conn = pool.get().await.unwrap();
    let _: () = redis::cmd("FLUSHALL").query_async(&mut *conn).await.unwrap();
}

fn get_unique_tenant() -> String {
    let id = TEST_TENANT_COUNTER.fetch_add(1, Ordering::SeqCst);
    format!("test-{}", id)
}

// Helper to parse old SRN format for tests
fn parse_srn(srn: &str) -> (&str, u32) {
    let parts: Vec<&str> = srn.split(':').collect();
    let entity_type = parts[0];
    let id_str = parts[1].trim_start_matches(|c: char| !c.is_numeric());
    let id = id_str.parse::<u32>().unwrap();
    (entity_type, id)
}

#[tokio::test]
async fn test_basic_correctness() {
    // Scenario: 1 user in 3 groups, 1 grid in 5 collections
    // Groups 10, 20 have grants on collection 100
    // Group 20, 30 have grants on collection 200
    // Expected: 4 pairs

    let pool = setup_test_redis().await;
    clear_redis(&pool).await;

    let store = BitmapStore::new(pool.clone());
    let engine = ComputeEngine::new(pool.clone());

    let tenant = get_unique_tenant();

    // Setup data
    store.add(&tenant, "user:u_742", "group:g_10").await.unwrap();
    store.add(&tenant, "user:u_742", "group:g_20").await.unwrap();
    store.add(&tenant, "user:u_742", "group:g_30").await.unwrap();

    store.add(&tenant, "grid:r_9001", "collection:c_100").await.unwrap();
    store.add(&tenant, "grid:r_9001", "collection:c_200").await.unwrap();

    store.add(&tenant, "group:g_10", "collection:c_100").await.unwrap();
    store.add(&tenant, "group:g_20", "collection:c_100").await.unwrap();
    store.add(&tenant, "group:g_20", "collection:c_200").await.unwrap();
    store.add(&tenant, "group:g_30", "collection:c_200").await.unwrap();

    // Query
    let (subj_type, subj_id) = parse_srn("user:u_742");
    let (res_type, res_id) = parse_srn("grid:r_9001");
    let pairs = engine.compute_pairs(
        &tenant,
        heimdall::cache::type_conversion::parse_principal_type(subj_type).unwrap(),
        subj_id,
        heimdall::cache::type_conversion::parse_resource_type(res_type).unwrap(),
        res_id
    ).await.unwrap();

    // Debug output
    println!("Tenant: {}", tenant);
    println!("Returned {} pairs:", pairs.len());
    for p in &pairs {
        println!("  ({}, {})", p.principal_id, p.scope_id);
    }

    // Verify
    assert_eq!(pairs.len(), 4, "Should return 4 pairs, got {}", pairs.len());

    let expected = vec![
        (10, 100),  // group_10 → collection_100
        (20, 100),  // group_20 → collection_100
        (20, 200),  // group_20 → collection_200
        (30, 200),  // group_30 → collection_200
    ];

    let actual: Vec<(u32, u32)> = pairs
        .iter()
        .map(|p| (p.principal_id, p.scope_id))
        .collect();

    for exp in expected {
        assert!(actual.contains(&exp), "Missing pair: {:?}", exp);
    }

    // All should be transitive
    assert!(pairs.iter().all(|p| p.is_transitive), "All should be transitive");
    assert!(pairs.iter().all(|p| p.scope_type == "collection"), "All should be collection");
}

#[tokio::test]
async fn test_no_grants() {
    // Scenario: User in groups, grid in collections, but NO grants
    // Expected: 0 pairs

    let pool = setup_test_redis().await;
    clear_redis(&pool).await;

    let store = BitmapStore::new(pool.clone());
    let engine = ComputeEngine::new(pool.clone());

    let tenant = get_unique_tenant();

    store.add(&tenant, "user:u_742", "group:g_10").await.unwrap();
    store.add(&tenant, "grid:r_9001", "collection:c_100").await.unwrap();
    // No grants added!

    let (subj_type, subj_id) = parse_srn("user:u_742");
    let (res_type, res_id) = parse_srn("grid:r_9001");
    let pairs = engine.compute_pairs(
        &tenant,
        heimdall::cache::type_conversion::parse_principal_type(subj_type).unwrap(),
        subj_id,
        heimdall::cache::type_conversion::parse_resource_type(res_type).unwrap(),
        res_id
    ).await.unwrap();

    assert_eq!(pairs.len(), 0, "Should return 0 pairs when no grants exist");
}

#[tokio::test]
async fn test_user_not_in_group_with_grant() {
    // Scenario: User NOT in group that has grant
    // Expected: 0 pairs

    let pool = setup_test_redis().await;
    clear_redis(&pool).await;

    let store = BitmapStore::new(pool.clone());
    let engine = ComputeEngine::new(pool.clone());

    let tenant = get_unique_tenant();

    store.add(&tenant, "user:u_742", "group:g_10").await.unwrap();
    store.add(&tenant, "grid:r_9001", "collection:c_100").await.unwrap();
    store.add(&tenant, "group:g_20", "collection:c_100").await.unwrap();  // Different group!

    let (subj_type, subj_id) = parse_srn("user:u_742");
    let (res_type, res_id) = parse_srn("grid:r_9001");
    let pairs = engine.compute_pairs(
        &tenant,
        heimdall::cache::type_conversion::parse_principal_type(subj_type).unwrap(),
        subj_id,
        heimdall::cache::type_conversion::parse_resource_type(res_type).unwrap(),
        res_id
    ).await.unwrap();

    assert_eq!(pairs.len(), 0, "Should return 0 pairs when user not in group with grant");
}

#[tokio::test]
async fn test_grid_not_in_collection_with_grant() {
    // Scenario: Grid NOT in collection that has grant
    // Expected: 0 pairs

    let pool = setup_test_redis().await;
    clear_redis(&pool).await;

    let store = BitmapStore::new(pool.clone());
    let engine = ComputeEngine::new(pool.clone());

    let tenant = get_unique_tenant();

    store.add(&tenant, "user:u_742", "group:g_10").await.unwrap();
    store.add(&tenant, "grid:r_9001", "collection:c_100").await.unwrap();
    store.add(&tenant, "group:g_10", "collection:c_200").await.unwrap();  // Different collection!

    let (subj_type, subj_id) = parse_srn("user:u_742");
    let (res_type, res_id) = parse_srn("grid:r_9001");
    let pairs = engine.compute_pairs(
        &tenant,
        heimdall::cache::type_conversion::parse_principal_type(subj_type).unwrap(),
        subj_id,
        heimdall::cache::type_conversion::parse_resource_type(res_type).unwrap(),
        res_id
    ).await.unwrap();

    assert_eq!(pairs.len(), 0, "Should return 0 pairs when grid not in collection with grant");
}

#[tokio::test]
async fn test_aggregate_filter_reduction() {
    // Scenario: User in 3 groups, but only 1 relevant (tests aggregate filter)
    // 100 groups total, user in [10, 20, 30]
    // Grid in collection_100
    // Only group_20 has grant on collection_100
    // Expected: 1 pair

    let pool = setup_test_redis().await;
    clear_redis(&pool).await;

    let store = BitmapStore::new(pool.clone());
    let engine = ComputeEngine::new(pool.clone());

    let tenant = get_unique_tenant();

    // User in groups
    store.add(&tenant, "user:u_742", "group:g_10").await.unwrap();
    store.add(&tenant, "user:u_742", "group:g_20").await.unwrap();
    store.add(&tenant, "user:u_742", "group:g_30").await.unwrap();

    // Grid in collection
    store.add(&tenant, "grid:r_9001", "collection:c_100").await.unwrap();

    // Add many irrelevant grants (to populate aggregate filter)
    for g in [5, 15, 25, 35, 45, 55] {
        store.add(&tenant, &format!("group:g_{}", g), "collection:c_500").await.unwrap();
    }

    // Only one relevant grant
    store.add(&tenant, "group:g_20", "collection:c_100").await.unwrap();

    let (subj_type, subj_id) = parse_srn("user:u_742");
    let (res_type, res_id) = parse_srn("grid:r_9001");
    let pairs = engine.compute_pairs(
        &tenant,
        heimdall::cache::type_conversion::parse_principal_type(subj_type).unwrap(),
        subj_id,
        heimdall::cache::type_conversion::parse_resource_type(res_type).unwrap(),
        res_id
    ).await.unwrap();

    println!("Tenant: {}", tenant);
    println!("Returned {} pairs:", pairs.len());
    for p in &pairs {
        println!("  ({}, {})", p.principal_id, p.scope_id);
    }

    assert_eq!(pairs.len(), 1, "Should return exactly 1 pair, got {} pairs", pairs.len());
    assert_eq!(pairs[0].principal_id, 20);
    assert_eq!(pairs[0].scope_id, 100);
}

#[tokio::test]
async fn test_multiple_chunks() {
    // Scenario: Collections spread across multiple chunks
    // User in group_10
    // Grid in collections [100, 100100] (chunks 0 and 1)
    // Group_10 has grants on both
    // Expected: 2 pairs

    let pool = setup_test_redis().await;
    clear_redis(&pool).await;

    let store = BitmapStore::new(pool.clone());
    let engine = ComputeEngine::new(pool.clone());

    let tenant = get_unique_tenant();

    store.add(&tenant, "user:u_742", "group:g_10").await.unwrap();

    store.add(&tenant, "grid:r_9001", "collection:c_100").await.unwrap();
    store.add(&tenant, "grid:r_9001", "collection:c_100100").await.unwrap();

    store.add(&tenant, "group:g_10", "collection:c_100").await.unwrap();
    store.add(&tenant, "group:g_10", "collection:c_100100").await.unwrap();

    let (subj_type, subj_id) = parse_srn("user:u_742");
    let (res_type, res_id) = parse_srn("grid:r_9001");
    let pairs = engine.compute_pairs(
        &tenant,
        heimdall::cache::type_conversion::parse_principal_type(subj_type).unwrap(),
        subj_id,
        heimdall::cache::type_conversion::parse_resource_type(res_type).unwrap(),
        res_id
    ).await.unwrap();

    assert_eq!(pairs.len(), 2, "Should handle multiple chunks");

    let actual: Vec<u32> = pairs.iter().map(|p| p.scope_id).collect();
    assert!(actual.contains(&100));
    assert!(actual.contains(&100100));
}

#[tokio::test]
async fn test_cascade_to_workspace() {
    // Scenario: Test cascading from collection → workspace
    // User in group_10
    // Grid in collection_100
    // Collection_100 in workspace_7
    // Group_10 has grant on workspace_7
    // Expected: 2 pairs (collection + workspace)

    let pool = setup_test_redis().await;
    clear_redis(&pool).await;

    let store = BitmapStore::new(pool.clone());
    let engine = ComputeEngine::new(pool.clone());

    let tenant = get_unique_tenant();

    store.add(&tenant, "user:u_742", "group:g_10").await.unwrap();
    store.add(&tenant, "grid:r_9001", "collection:c_100").await.unwrap();
    store.add(&tenant, "collection:c_100", "workspace:w_7").await.unwrap();
    store.add(&tenant, "group:g_10", "collection:c_100").await.unwrap();
    store.add(&tenant, "group:g_10", "workspace:w_7").await.unwrap();

    let (subj_type, subj_id) = parse_srn("user:u_742");
    let (res_type, res_id) = parse_srn("grid:r_9001");
    let pairs = engine.compute_pairs(
        &tenant,
        heimdall::cache::type_conversion::parse_principal_type(subj_type).unwrap(),
        subj_id,
        heimdall::cache::type_conversion::parse_resource_type(res_type).unwrap(),
        res_id
    ).await.unwrap();

    assert!(pairs.len() >= 2, "Should return collection + workspace pairs, got {}", pairs.len());

    let collections: Vec<_> = pairs.iter().filter(|p| p.scope_type == "collection").collect();
    let workspaces: Vec<_> = pairs.iter().filter(|p| p.scope_type == "workspace").collect();

    assert_eq!(collections.len(), 1, "Should have 1 collection pair");
    assert_eq!(workspaces.len(), 1, "Should have 1 workspace pair");
    assert_eq!(workspaces[0].scope_id, 7, "Workspace ID should be 7");
}

#[tokio::test]
async fn test_no_duplicate_pairs() {
    // Scenario: Same pair might be reachable via multiple paths
    // Ensure deduplication works

    let pool = setup_test_redis().await;
    clear_redis(&pool).await;

    let store = BitmapStore::new(pool.clone());
    let engine = ComputeEngine::new(pool.clone());

    let tenant = get_unique_tenant();

    store.add(&tenant, "user:u_742", "group:g_10").await.unwrap();
    store.add(&tenant, "grid:r_9001", "collection:c_100").await.unwrap();
    store.add(&tenant, "grid:r_9001", "collection:c_200").await.unwrap();

    // Same grant on both collections
    store.add(&tenant, "group:g_10", "collection:c_100").await.unwrap();
    store.add(&tenant, "group:g_10", "collection:c_200").await.unwrap();

    let (subj_type, subj_id) = parse_srn("user:u_742");
    let (res_type, res_id) = parse_srn("grid:r_9001");
    let pairs = engine.compute_pairs(
        &tenant,
        heimdall::cache::type_conversion::parse_principal_type(subj_type).unwrap(),
        subj_id,
        heimdall::cache::type_conversion::parse_resource_type(res_type).unwrap(),
        res_id
    ).await.unwrap();

    // Check no duplicates
    let mut sorted_pairs: Vec<_> = pairs.iter().map(|p| (p.principal_id, p.scope_id)).collect();
    sorted_pairs.sort();
    sorted_pairs.dedup();

    assert_eq!(sorted_pairs.len(), pairs.len(), "Should not return duplicate pairs");
}

#[tokio::test]
async fn test_empty_user_groups() {
    // Scenario: User has no groups
    // Expected: 0 pairs (only group grants are cached)

    let pool = setup_test_redis().await;
    clear_redis(&pool).await;

    let store = BitmapStore::new(pool.clone());
    let engine = ComputeEngine::new(pool.clone());

    let tenant = get_unique_tenant();

    // No user→group memberships
    store.add(&tenant, "grid:r_9001", "collection:c_100").await.unwrap();
    store.add(&tenant, "group:g_10", "collection:c_100").await.unwrap();

    let (subj_type, subj_id) = parse_srn("user:u_742");
    let (res_type, res_id) = parse_srn("grid:r_9001");
    let pairs = engine.compute_pairs(
        &tenant,
        heimdall::cache::type_conversion::parse_principal_type(subj_type).unwrap(),
        subj_id,
        heimdall::cache::type_conversion::parse_resource_type(res_type).unwrap(),
        res_id
    ).await.unwrap();

    assert_eq!(pairs.len(), 0, "User with no groups should get 0 pairs");
}

#[tokio::test]
async fn test_large_scale_correctness() {
    // Scenario: Realistic scale - 50 groups, 100 collections
    // Verify all expected pairs are returned

    let pool = setup_test_redis().await;
    clear_redis(&pool).await;

    let store = BitmapStore::new(pool.clone());
    let engine = ComputeEngine::new(pool.clone());

    let tenant = get_unique_tenant();
    let user_groups = vec![10, 20, 30, 40, 50];

    // User in 5 groups
    for g in &user_groups {
        store.add(&tenant, "user:u_742", &format!("group:g_{}", g)).await.unwrap();
    }

    // Grid in 100 collections
    for i in 0..100 {
        let coll_id = 100000 + i;
        store.add(&tenant, "grid:r_9001", &format!("collection:c_{}", coll_id)).await.unwrap();
    }

    // Each of user's 5 groups has grants on 20 collections (50% of their collections)
    let mut expected_pairs = 0;
    for g in &user_groups {
        for i in (0..100).step_by(5) {  // Every 5th collection
            let coll_id = 100000 + i;
            store.add(&tenant, &format!("group:g_{}", g), &format!("collection:c_{}", coll_id)).await.unwrap();
            expected_pairs += 1;
        }
    }

    let (subj_type, subj_id) = parse_srn("user:u_742");
    let (res_type, res_id) = parse_srn("grid:r_9001");
    let pairs = engine.compute_pairs(
        &tenant,
        heimdall::cache::type_conversion::parse_principal_type(subj_type).unwrap(),
        subj_id,
        heimdall::cache::type_conversion::parse_resource_type(res_type).unwrap(),
        res_id
    ).await.unwrap();

    assert_eq!(pairs.len(), expected_pairs, "Should return {} pairs, got {}", expected_pairs, pairs.len());

    // Verify all pairs are for user's groups
    for pair in &pairs {
        assert!(user_groups.contains(&pair.principal_id), "Pair has group not in user's groups: {}", pair.principal_id);
    }

    // Verify all pairs are for grid's collections
    for pair in &pairs {
        assert!(pair.scope_id >= 100000 && pair.scope_id < 100100, "Pair has collection not in grid: {}", pair.scope_id);
    }
}

#[tokio::test]
async fn test_different_tenants_isolated() {
    // Scenario: Data for two tenants, ensure no cross-contamination
    // Expected: Each tenant sees only their data

    let pool = setup_test_redis().await;
    clear_redis(&pool).await;

    let store = BitmapStore::new(pool.clone());
    let engine = ComputeEngine::new(pool.clone());

    // Tenant 1 data
    let tenant1 = get_unique_tenant();
    store.add(&tenant1, "user:u_742", "group:g_10").await.unwrap();
    store.add(&tenant1, "grid:r_9001", "collection:c_100").await.unwrap();
    store.add(&tenant1, "group:g_10", "collection:c_100").await.unwrap();

    // Tenant 2 data (different user/grid/collection IDs)
    let tenant2 = get_unique_tenant();
    store.add(&tenant2, "user:u_742", "group:g_10").await.unwrap();
    store.add(&tenant2, "grid:r_9001", "collection:c_200").await.unwrap();
    store.add(&tenant2, "group:g_10", "collection:c_200").await.unwrap();

    // Query tenant 1
    let (subj_type, subj_id) = parse_srn("user:u_742");
    let (res_type, res_id) = parse_srn("grid:r_9001");
    let pairs_123 = engine.compute_pairs(
        &tenant1,
        heimdall::cache::type_conversion::parse_principal_type(subj_type).unwrap(),
        subj_id,
        heimdall::cache::type_conversion::parse_resource_type(res_type).unwrap(),
        res_id
    ).await.unwrap();
    assert_eq!(pairs_123.len(), 1);
    assert_eq!(pairs_123[0].scope_id, 100);

    // Query tenant 2
    let (subj_type, subj_id) = parse_srn("user:u_742");
    let (res_type, res_id) = parse_srn("grid:r_9001");
    let pairs_456 = engine.compute_pairs(
        &tenant2,
        heimdall::cache::type_conversion::parse_principal_type(subj_type).unwrap(),
        subj_id,
        heimdall::cache::type_conversion::parse_resource_type(res_type).unwrap(),
        res_id
    ).await.unwrap();
    assert_eq!(pairs_456.len(), 1);
    assert_eq!(pairs_456[0].scope_id, 200);
}

#[tokio::test]
async fn test_set_user_groups_correctness() {
    // Verify SET storage for user→groups works correctly
    let pool = setup_test_redis().await;
    clear_redis(&pool).await;

    let store = BitmapStore::new(pool.clone());
    let tenant = get_unique_tenant();

    store.add(&tenant, "user:u_742", "group:g_10").await.unwrap();
    store.add(&tenant, "user:u_742", "group:g_20").await.unwrap();
    store.add(&tenant, "user:u_742", "group:g_30").await.unwrap();

    // Verify stored as SET
    let mut conn = pool.get().await.unwrap();
    let members: Vec<u32> = redis::cmd("SMEMBERS")
        .arg(format!("set:user2group:{}:742", tenant))
        .query_async(&mut *conn)
        .await
        .unwrap();

    assert_eq!(members.len(), 3);
    assert!(members.contains(&10));
    assert!(members.contains(&20));
    assert!(members.contains(&30));
}

#[tokio::test]
async fn test_bitmap_group_grants_correctness() {
    // Verify bitmap storage for group→collection works correctly
    let pool = setup_test_redis().await;
    clear_redis(&pool).await;

    let store = BitmapStore::new(pool.clone());
    let tenant = get_unique_tenant();

    store.add(&tenant, "group:g_10", "collection:c_420").await.unwrap();
    store.add(&tenant, "group:g_10", "collection:c_5030").await.unwrap();

    // Verify stored as bitmap
    let mut conn = pool.get().await.unwrap();

    let bit_420: bool = redis::cmd("GETBIT")
        .arg(format!("bm:group2collection:{}:10:c0", tenant))
        .arg(420)
        .query_async(&mut *conn)
        .await
        .unwrap();

    let bit_5030: bool = redis::cmd("GETBIT")
        .arg(format!("bm:group2collection:{}:10:c0", tenant))
        .arg(5030)
        .query_async(&mut *conn)
        .await
        .unwrap();

    assert_eq!(bit_420, true, "Bit 420 should be set");
    assert_eq!(bit_5030, true, "Bit 5030 should be set");

    // Verify aggregate index
    let agg: Vec<u32> = redis::cmd("SMEMBERS")
        .arg(format!("idx:agg:group2collection:{}:c0", tenant))
        .query_async(&mut *conn)
        .await
        .unwrap();

    assert!(agg.contains(&10), "Group 10 should be in aggregate index");
}

#[tokio::test]
async fn test_user_grant_on_workspace_no_group_grants() {
    // Scenario: User has direct grant on workspace, but NO groups have grants on that workspace
    // This tests if we find workspaces that ONLY the user has access to
    //
    // Grid 9001 is in workspaces [7, 8]
    // group:10 → workspace:7 ✅ (group has grant)
    // user:742 → workspace:8 ✅ (ONLY user has grant, no groups!)
    //
    // Expected: Should find BOTH workspace:7 AND workspace:8

    let pool = setup_test_redis().await;
    clear_redis(&pool).await;

    let store = BitmapStore::new(pool.clone());
    let engine = ComputeEngine::new(pool.clone());

    let tenant = get_unique_tenant();

    // User in group 10
    store.add(&tenant, "user:u_742", "group:g_10").await.unwrap();

    // Grid in two workspaces
    store.add(&tenant, "grid:r_9001", "workspace:w_7").await.unwrap();
    store.add(&tenant, "grid:r_9001", "workspace:w_8").await.unwrap();

    // group:10 has grant on workspace:7 ONLY
    store.add(&tenant, "group:g_10", "workspace:w_7").await.unwrap();

    // user:742 has direct grant on workspace:8 ONLY (no groups!)
    store.add(&tenant, "user:u_742", "workspace:w_8").await.unwrap();

    // Query
    let (subj_type, subj_id) = parse_srn("user:u_742");
    let (res_type, res_id) = parse_srn("grid:r_9001");
    let pairs = engine.compute_pairs(
        &tenant,
        heimdall::cache::type_conversion::parse_principal_type(subj_type).unwrap(),
        subj_id,
        heimdall::cache::type_conversion::parse_resource_type(res_type).unwrap(),
        res_id
    ).await.unwrap();

    // Debug output
    println!("Tenant: {}", tenant);
    println!("Returned {} pairs:", pairs.len());
    for p in &pairs {
        println!("  {} {} → {} {}", p.principal_type, p.principal_id, p.scope_type, p.scope_id);
    }

    // Find workspace pairs
    let workspace_pairs: Vec<_> = pairs.iter()
        .filter(|p| p.scope_type == "workspace")
        .collect();

    println!("Workspace pairs: {}", workspace_pairs.len());

    // Should find BOTH workspaces
    let workspace_7_found = workspace_pairs.iter().any(|p| p.scope_id == 7);
    let workspace_8_found = workspace_pairs.iter().any(|p| p.scope_id == 8);

    assert!(workspace_7_found, "Should find workspace:7 (group grant)");
    assert!(workspace_8_found, "Should find workspace:8 (user grant) - BUG if this fails!");

    // Verify the principals
    assert!(workspace_pairs.iter().any(|p| p.principal_id == 10 && p.scope_id == 7),
            "Should have group:10 → workspace:7");
    assert!(workspace_pairs.iter().any(|p| p.principal_id == 742 && p.scope_id == 8),
            "Should have user:742 → workspace:8");
}

#[tokio::test]
async fn test_user_grant_on_portfolio_no_group_grants() {
    // Scenario: User has direct grant on portfolio, but NO groups have grants
    // Grid 9001 → workspace:7 → portfolio:3
    // user:742 → portfolio:3 ✅ (ONLY user has grant, no groups!)
    // Expected: Should find portfolio:3

    let pool = setup_test_redis().await;
    clear_redis(&pool).await;

    let store = BitmapStore::new(pool.clone());
    let engine = ComputeEngine::new(pool.clone());

    let tenant = get_unique_tenant();

    // User in group 10
    store.add(&tenant, "user:u_742", "group:g_10").await.unwrap();

    // Grid → workspace → portfolio chain
    store.add(&tenant, "grid:r_9001", "workspace:w_7").await.unwrap();
    store.add(&tenant, "workspace:w_7", "portfolio:p_3").await.unwrap();

    // Group has grant on workspace (so workspace:7 is found)
    store.add(&tenant, "group:g_10", "workspace:w_7").await.unwrap();

    // ONLY user has grant on portfolio:3 (no groups!)
    store.add(&tenant, "user:u_742", "portfolio:p_3").await.unwrap();

    // Query
    let (subj_type, subj_id) = parse_srn("user:u_742");
    let (res_type, res_id) = parse_srn("grid:r_9001");
    let pairs = engine.compute_pairs(
        &tenant,
        heimdall::cache::type_conversion::parse_principal_type(subj_type).unwrap(),
        subj_id,
        heimdall::cache::type_conversion::parse_resource_type(res_type).unwrap(),
        res_id
    ).await.unwrap();

    println!("Returned {} pairs:", pairs.len());
    for p in &pairs {
        println!("  {} {} → {} {}", p.principal_type, p.principal_id, p.scope_type, p.scope_id);
    }

    // Find portfolio pairs
    let portfolio_pairs: Vec<_> = pairs.iter()
        .filter(|p| p.scope_type == "portfolio")
        .collect();

    assert!(!portfolio_pairs.is_empty(), "Should find portfolio:3 (user grant) - BUG if this fails!");
    assert!(portfolio_pairs.iter().any(|p| p.principal_id == 742 && p.scope_id == 3),
            "Should have user:742 → portfolio:3");
}

#[tokio::test]
async fn test_grid_direct_workspace_no_collections() {
    // Scenario: Grid has DIRECT workspace membership (not through collections)
    // Tests the grid→workspace direct path
    // Grid 9001 directly in workspace:7 (no collections involved)
    // group:10 → workspace:7 ✅
    // user:742 → workspace:7 ✅
    // Expected: Both should be found

    let pool = setup_test_redis().await;
    clear_redis(&pool).await;

    let store = BitmapStore::new(pool.clone());
    let engine = ComputeEngine::new(pool.clone());

    let tenant = get_unique_tenant();

    // User in group 10
    store.add(&tenant, "user:u_742", "group:g_10").await.unwrap();

    // Grid DIRECTLY in workspace (no collections!)
    store.add(&tenant, "grid:r_9001", "workspace:w_7").await.unwrap();

    // Both user and group have grants
    store.add(&tenant, "group:g_10", "workspace:w_7").await.unwrap();
    store.add(&tenant, "user:u_742", "workspace:w_7").await.unwrap();

    // Query
    let (subj_type, subj_id) = parse_srn("user:u_742");
    let (res_type, res_id) = parse_srn("grid:r_9001");
    let pairs = engine.compute_pairs(
        &tenant,
        heimdall::cache::type_conversion::parse_principal_type(subj_type).unwrap(),
        subj_id,
        heimdall::cache::type_conversion::parse_resource_type(res_type).unwrap(),
        res_id
    ).await.unwrap();

    println!("Returned {} pairs:", pairs.len());
    for p in &pairs {
        println!("  {} {} → {} {}", p.principal_type, p.principal_id, p.scope_type, p.scope_id);
    }

    let workspace_pairs: Vec<_> = pairs.iter()
        .filter(|p| p.scope_type == "workspace")
        .collect();

    assert_eq!(workspace_pairs.len(), 2, "Should find 2 workspace pairs (user + group)");
    assert!(workspace_pairs.iter().any(|p| p.principal_id == 10 && p.scope_id == 7),
            "Should have group:10 → workspace:7");
    assert!(workspace_pairs.iter().any(|p| p.principal_id == 742 && p.scope_id == 7),
            "Should have user:742 → workspace:7");
}

#[tokio::test]
async fn test_mixed_workspace_grants() {
    // Scenario: Multiple workspaces with different grant patterns
    // workspace:7 - both user and groups have grants
    // workspace:8 - ONLY user has grant
    // workspace:9 - ONLY groups have grants
    // Expected: Find all 3 workspaces

    let pool = setup_test_redis().await;
    clear_redis(&pool).await;

    let store = BitmapStore::new(pool.clone());
    let engine = ComputeEngine::new(pool.clone());

    let tenant = get_unique_tenant();

    // User in groups
    store.add(&tenant, "user:u_742", "group:g_10").await.unwrap();
    store.add(&tenant, "user:u_742", "group:g_20").await.unwrap();

    // Grid in 3 workspaces
    store.add(&tenant, "grid:r_9001", "workspace:w_7").await.unwrap();
    store.add(&tenant, "grid:r_9001", "workspace:w_8").await.unwrap();
    store.add(&tenant, "grid:r_9001", "workspace:w_9").await.unwrap();

    // workspace:7 - both user and groups
    store.add(&tenant, "user:u_742", "workspace:w_7").await.unwrap();
    store.add(&tenant, "group:g_10", "workspace:w_7").await.unwrap();
    store.add(&tenant, "group:g_20", "workspace:w_7").await.unwrap();

    // workspace:8 - ONLY user (no groups!)
    store.add(&tenant, "user:u_742", "workspace:w_8").await.unwrap();

    // workspace:9 - ONLY groups (no user!)
    store.add(&tenant, "group:g_10", "workspace:w_9").await.unwrap();

    // Query
    let (subj_type, subj_id) = parse_srn("user:u_742");
    let (res_type, res_id) = parse_srn("grid:r_9001");
    let pairs = engine.compute_pairs(
        &tenant,
        heimdall::cache::type_conversion::parse_principal_type(subj_type).unwrap(),
        subj_id,
        heimdall::cache::type_conversion::parse_resource_type(res_type).unwrap(),
        res_id
    ).await.unwrap();

    println!("Returned {} pairs:", pairs.len());
    for p in &pairs {
        println!("  {} {} → {} {}", p.principal_type, p.principal_id, p.scope_type, p.scope_id);
    }

    let workspace_pairs: Vec<_> = pairs.iter()
        .filter(|p| p.scope_type == "workspace")
        .collect();

    println!("Workspace pairs: {}", workspace_pairs.len());

    // Should find ALL 3 workspaces
    assert!(workspace_pairs.iter().any(|p| p.scope_id == 7), "Should find workspace:7 (user + groups)");
    assert!(workspace_pairs.iter().any(|p| p.scope_id == 8), "Should find workspace:8 (user only) - BUG if fails!");
    assert!(workspace_pairs.iter().any(|p| p.scope_id == 9), "Should find workspace:9 (groups only)");

    // Verify specific grants
    assert!(workspace_pairs.iter().any(|p| p.principal_id == 742 && p.scope_id == 7), "user:742 → ws:7");
    assert!(workspace_pairs.iter().any(|p| p.principal_id == 10 && p.scope_id == 7), "group:10 → ws:7");
    assert!(workspace_pairs.iter().any(|p| p.principal_id == 20 && p.scope_id == 7), "group:20 → ws:7");
    assert!(workspace_pairs.iter().any(|p| p.principal_id == 742 && p.scope_id == 8), "user:742 → ws:8");
    assert!(workspace_pairs.iter().any(|p| p.principal_id == 10 && p.scope_id == 9), "group:10 → ws:9");
}

