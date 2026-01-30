// Test that the generated schema code works correctly
// This includes the generated code from build.rs

// Include the generated code
include!(concat!(env!("OUT_DIR"), "/schema_types.rs"));

#[test]
fn test_principal_type_conversions() {
    // Test User
    assert_eq!(PrincipalType::User.as_str(), "user");
    assert_eq!(PrincipalType::from_str("user"), Some(PrincipalType::User));
    assert_eq!(PrincipalType::User.uses_aggregates(), true);

    // Test Group
    assert_eq!(PrincipalType::Group.as_str(), "group");
    assert_eq!(PrincipalType::from_str("group"), Some(PrincipalType::Group));
    assert_eq!(PrincipalType::Group.uses_aggregates(), false);

    // Test invalid
    assert_eq!(PrincipalType::from_str("unknown"), None);
}

#[test]
fn test_resource_type_conversions() {
    // Test Grid
    assert_eq!(ResourceType::Grid.as_str(), "grid");
    assert_eq!(ResourceType::from_str("grid"), Some(ResourceType::Grid));

    // Test alias "dashboard" → Grid
    assert_eq!(ResourceType::from_str("dashboard"), Some(ResourceType::Grid));

    // Test Collection
    assert_eq!(ResourceType::Collection.as_str(), "collection");
    assert_eq!(ResourceType::from_str("collection"), Some(ResourceType::Collection));

    // Test invalid
    assert_eq!(ResourceType::from_str("unknown"), None);
}

#[test]
fn test_relationship_type_metadata() {
    // Test Grants relationship
    assert_eq!(RelationshipType::Grants.storage_strategy(), StorageStrategy::Bitmap);
    assert_eq!(RelationshipType::Grants.uses_aggregates(), true);
    assert_eq!(RelationshipType::Grants.is_bidirectional(), true);
}

#[test]
fn test_relationship_lookup() {
    // Test user → grid = Grants (Principal → Resource)
    assert_eq!(
        lookup_principal_to_resource(PrincipalType::User, ResourceType::Grid),
        Some(RelationshipType::Grants)
    );

    // Test user → collection = Grants (Principal → Resource)
    assert_eq!(
        lookup_principal_to_resource(PrincipalType::User, ResourceType::Collection),
        Some(RelationshipType::Grants)
    );

    // Test group → grid = Grants (Principal → Resource)
    assert_eq!(
        lookup_principal_to_resource(PrincipalType::Group, ResourceType::Grid),
        Some(RelationshipType::Grants)
    );

    // Test group → collection = Grants (Principal → Resource)
    assert_eq!(
        lookup_principal_to_resource(PrincipalType::Group, ResourceType::Collection),
        Some(RelationshipType::Grants)
    );
}

#[test]
fn test_enum_sizes() {
    use std::mem::size_of;

    // Enums should be 1 byte (u8)
    assert_eq!(size_of::<PrincipalType>(), 1);
    assert_eq!(size_of::<ResourceType>(), 1);
    assert_eq!(size_of::<RelationshipType>(), 1);
    assert_eq!(size_of::<StorageStrategy>(), 1);
}
