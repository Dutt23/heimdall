/// Test that new entity types work WITHOUT any code changes!
/// This proves the schema-driven architecture.
///
/// New entity types added to schema.yaml:
/// - flow, folder, connection, credential
///
/// Hierarchy: flow → folder → connection → credential

use heimdall::{PrincipalType, ResourceType, RelationshipType};
use heimdall::cache::{BitmapStore, ComputeEngine};
use deadpool_redis::{Config, Runtime};

// Helper to parse old SRN format for tests
fn parse_srn(srn: &str) -> (&str, u32) {
    let parts: Vec<&str> = srn.split(':').collect();
    let entity_type = parts[0];
    let id_str = parts[1].trim_start_matches(|c: char| !c.is_numeric());
    let id = id_str.parse::<u32>().unwrap();
    (entity_type, id)
}

async fn setup_test_redis() -> deadpool_redis::Pool {
    let cfg = Config::from_url("redis://localhost:6379");
    cfg.create_pool(Some(Runtime::Tokio1)).unwrap()
}

#[tokio::test]
async fn test_new_entity_types_generated() {
    // Verify new types exist in generated enums (compile-time check!)
    let _flow = ResourceType::Flow;
    let _folder = ResourceType::Folder;
    let _connection = ResourceType::Connection;
    let _credential = ResourceType::Credential;

    // Verify they have string representations
    assert_eq!(ResourceType::Flow.as_str(), "flow");
    assert_eq!(ResourceType::Folder.as_str(), "folder");
    assert_eq!(ResourceType::Connection.as_str(), "connection");
    assert_eq!(ResourceType::Credential.as_str(), "credential");
}

#[tokio::test]
async fn test_new_hierarchy_generated() {
    // Verify hierarchy is correctly generated
    let flow_parents = ResourceType::Flow.parent_types();
    assert_eq!(flow_parents.len(), 1);
    assert_eq!(flow_parents[0].0, ResourceType::Folder);
    assert_eq!(flow_parents[0].1, RelationshipType::FlowContainment);

    let folder_parents = ResourceType::Folder.parent_types();
    assert_eq!(folder_parents.len(), 1);
    assert_eq!(folder_parents[0].0, ResourceType::Connection);

    let connection_parents = ResourceType::Connection.parent_types();
    assert_eq!(connection_parents.len(), 1);
    assert_eq!(connection_parents[0].0, ResourceType::Credential);

    // Credential is a leaf node
    let credential_parents = ResourceType::Credential.parent_types();
    assert_eq!(credential_parents.len(), 0);
}

#[tokio::test]
async fn test_flow_authorization_works() {
    // Test that authorization queries work with new types - NO CODE CHANGES!
    let pool = setup_test_redis().await;
    let store = BitmapStore::new(pool.clone());
    let engine = ComputeEngine::new(pool.clone());

    let tenant = "test-flows";

    // Setup: User u_1 in Group g_10
    store.add(tenant, "user:u_1", "group:g_10").await.unwrap();

    // Setup hierarchy: flow:f_100 → folder:d_50 → connection:c_20 → credential:r_5
    store.add(tenant, "flow:f_100", "folder:d_50").await.unwrap();
    store.add(tenant, "folder:d_50", "connection:c_20").await.unwrap();
    store.add(tenant, "connection:c_20", "credential:r_5").await.unwrap();

    // Grant: group g_10 has access to folder d_50
    store.add(tenant, "group:g_10", "folder:d_50").await.unwrap();

    // Query: Can user u_1 access flow f_100?
    let (subj_type, subj_id) = parse_srn("user:u_1");
    let (res_type, res_id) = parse_srn("flow:f_100");
    let pairs = engine.compute_pairs(
        tenant,
        heimdall::cache::type_conversion::parse_principal_type(subj_type).unwrap(),
        subj_id,
        heimdall::cache::type_conversion::parse_resource_type(res_type).unwrap(),
        res_id
    ).await.unwrap();

    // Should find the folder grant (transitive through hierarchy)
    println!("Returned {} pairs:", pairs.len());
    for p in &pairs {
        println!("  principal:{} → scope:{}:{}", p.principal_id, p.scope_type, p.scope_id);
    }

    // Verify we found the folder
    let has_folder_grant = pairs.iter().any(|p| {
        p.scope_type == "folder" && p.scope_id == 50 && p.principal_id == 10
    });
    assert!(has_folder_grant, "Should find folder:50 grant for group:10");
}

#[tokio::test]
async fn test_multiple_flows_in_folder() {
    // Test multiple flows in one folder
    let pool = setup_test_redis().await;
    let store = BitmapStore::new(pool.clone());
    let engine = ComputeEngine::new(pool.clone());

    let tenant = "test-multi-flows";

    // Setup: User u_2 in Group g_20
    store.add(tenant, "user:u_2", "group:g_20").await.unwrap();

    // Multiple flows in same folder
    store.add(tenant, "flow:f_101", "folder:d_60").await.unwrap();
    store.add(tenant, "flow:f_102", "folder:d_60").await.unwrap();
    store.add(tenant, "flow:f_103", "folder:d_60").await.unwrap();

    // Grant on folder
    store.add(tenant, "group:g_20", "folder:d_60").await.unwrap();

    // Query each flow
    for flow_id in [101, 102, 103] {
        let (subj_type, subj_id) = parse_srn("user:u_2");
        let res_srn = format!("flow:f_{}", flow_id);
        let (res_type, res_id) = parse_srn(&res_srn);
        let pairs = engine.compute_pairs(
            tenant,
            heimdall::cache::type_conversion::parse_principal_type(subj_type).unwrap(),
            subj_id,
            heimdall::cache::type_conversion::parse_resource_type(res_type).unwrap(),
            res_id
        ).await.unwrap();

        let has_folder = pairs.iter().any(|p| {
            p.scope_type == "folder" && p.scope_id == 60
        });
        assert!(has_folder, "Flow {} should have access to folder 60", flow_id);
    }
}

#[tokio::test]
async fn test_credential_cascade() {
    // Test full cascade: flow → folder → connection → credential
    let pool = setup_test_redis().await;
    let store = BitmapStore::new(pool.clone());
    let engine = ComputeEngine::new(pool.clone());

    let tenant = "test-cascade";

    // Setup user and group
    store.add(tenant, "user:u_3", "group:g_30").await.unwrap();

    // Full hierarchy
    store.add(tenant, "flow:f_200", "folder:d_70").await.unwrap();
    store.add(tenant, "folder:d_70", "connection:c_80").await.unwrap();
    store.add(tenant, "connection:c_80", "credential:r_90").await.unwrap();

    // Grant on credential (top level)
    store.add(tenant, "group:g_30", "credential:r_90").await.unwrap();

    // Query flow - should cascade all the way up
    let (subj_type, subj_id) = parse_srn("user:u_3");
    let (res_type, res_id) = parse_srn("flow:f_200");
    let pairs = engine.compute_pairs(
        tenant,
        heimdall::cache::type_conversion::parse_principal_type(subj_type).unwrap(),
        subj_id,
        heimdall::cache::type_conversion::parse_resource_type(res_type).unwrap(),
        res_id
    ).await.unwrap();

    println!("Full cascade - {} pairs:", pairs.len());
    for p in &pairs {
        println!("  {} → {}:{}", p.principal_id, p.scope_type, p.scope_id);
    }

    // Should find credential at the top
    let has_credential = pairs.iter().any(|p| {
        p.scope_type == "credential" && p.scope_id == 90
    });
    assert!(has_credential, "Should cascade to credential:90");
}
