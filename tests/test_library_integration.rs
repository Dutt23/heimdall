// Test that generated types are accessible from the library

use heimdall::{
    PrincipalType,
    ResourceType,
    RelationshipType,
    StorageStrategy,
    lookup_principal_to_resource,
    lookup_principal_to_principal,
    lookup_resource_to_resource,
};

#[test]
fn test_types_are_exported() {
    // Just verify all types compile
    let _p: PrincipalType = PrincipalType::User;
    let _r: ResourceType = ResourceType::Grid;
    let _rel: RelationshipType = RelationshipType::Grants;
    let _strat: StorageStrategy = StorageStrategy::Bitmap;
}

#[test]
fn test_lookup_functions_are_exported() {
    // Test Principal → Resource
    let result = lookup_principal_to_resource(PrincipalType::User, ResourceType::Grid);
    assert_eq!(result, Some(RelationshipType::Grants));

    // Test Principal → Principal
    let result = lookup_principal_to_principal(PrincipalType::User, PrincipalType::Group);
    assert_eq!(result, Some(RelationshipType::Membership));

    // Test Resource → Resource
    let result = lookup_resource_to_resource(ResourceType::Grid, ResourceType::Collection);
    assert_eq!(result, Some(RelationshipType::GridContainment));
}

#[test]
fn test_enum_methods() {
    // Test PrincipalType
    assert_eq!(PrincipalType::User.as_str(), "user");
    assert_eq!(PrincipalType::from_str("group"), Some(PrincipalType::Group));
    assert_eq!(PrincipalType::User.uses_aggregates(), true);

    // Test ResourceType
    assert_eq!(ResourceType::Grid.as_str(), "grid");
    assert_eq!(ResourceType::from_str("collection"), Some(ResourceType::Collection));
    assert_eq!(ResourceType::from_str("dashboard"), Some(ResourceType::Grid)); // alias

    // Test RelationshipType
    assert_eq!(RelationshipType::Grants.storage_strategy(), StorageStrategy::Bitmap);
    assert_eq!(RelationshipType::Grants.uses_aggregates(), true);
    assert_eq!(RelationshipType::Grants.is_bidirectional(), true);
}

#[test]
fn test_can_use_in_match() {
    let principal = PrincipalType::User;

    let message = match principal {
        PrincipalType::User => "It's a user",
        PrincipalType::Group => "It's a group",
    };

    assert_eq!(message, "It's a user");
}

#[test]
fn test_enum_equality() {
    assert_eq!(PrincipalType::User, PrincipalType::User);
    assert_ne!(PrincipalType::User, PrincipalType::Group);

    assert_eq!(ResourceType::Grid, ResourceType::Grid);
    assert_ne!(ResourceType::Grid, ResourceType::Collection);
}

#[test]
fn test_copy_semantics() {
    let p1 = PrincipalType::User;
    let p2 = p1; // Copy, not move

    // Both should still be usable
    assert_eq!(p1, PrincipalType::User);
    assert_eq!(p2, PrincipalType::User);
}
