// Test all relationship types: Principal→Principal, Principal→Resource, Resource→Resource

include!(concat!(env!("OUT_DIR"), "/schema_types.rs"));

#[test]
fn test_principal_to_principal_lookup() {
    // Test user → group (membership)
    let result = lookup_principal_to_principal(PrincipalType::User, PrincipalType::Group);
    assert!(result.is_some(), "user → group should have a relationship");

    let rel = result.unwrap();
    assert_eq!(rel.storage_strategy(), StorageStrategy::Set);
    assert_eq!(rel.uses_aggregates(), false);
}

#[test]
fn test_principal_to_resource_lookup() {
    // Test user → grid (grants)
    let result = lookup_principal_to_resource(PrincipalType::User, ResourceType::Grid);
    assert!(result.is_some(), "user → grid should have a relationship");

    let rel = result.unwrap();
    assert_eq!(rel.storage_strategy(), StorageStrategy::Bitmap);
    assert_eq!(rel.uses_aggregates(), true);
}

#[test]
fn test_resource_to_resource_lookup() {
    // Test grid → collection (containment)
    let result = lookup_resource_to_resource(ResourceType::Grid, ResourceType::Collection);
    assert!(result.is_some(), "grid → collection should have a relationship");

    let rel = result.unwrap();
    assert_eq!(rel.storage_strategy(), StorageStrategy::Bitmap);
    assert_eq!(rel.uses_aggregates(), false);
}

#[test]
fn test_invalid_principal_to_principal() {
    // Test user → user (should be None)
    assert_eq!(
        lookup_principal_to_principal(PrincipalType::User, PrincipalType::User),
        None
    );
}

#[test]
fn test_invalid_resource_to_resource() {
    // Test grid → grid (should be None)
    assert_eq!(
        lookup_resource_to_resource(ResourceType::Grid, ResourceType::Grid),
        None
    );
}

#[test]
fn test_all_lookup_functions_exist() {
    // Just verify all three lookup functions compile
    let _ = lookup_principal_to_principal(PrincipalType::User, PrincipalType::Group);
    let _ = lookup_principal_to_resource(PrincipalType::User, ResourceType::Grid);
    let _ = lookup_resource_to_resource(ResourceType::Grid, ResourceType::Collection);
}
