/// Test generated hierarchy methods

use heimdall::{PrincipalType, ResourceType, RelationshipType};

#[test]
fn test_principal_expansion() {
    // User expands to Group via Membership
    let expansions = PrincipalType::User.expand_to();
    assert_eq!(expansions.len(), 1);
    assert_eq!(expansions[0].0, PrincipalType::Group);
    assert_eq!(expansions[0].1, RelationshipType::Membership);

    // Group does not expand further
    let expansions = PrincipalType::Group.expand_to();
    assert_eq!(expansions.len(), 0);
}

#[test]
fn test_resource_hierarchy() {
    // Grid has Collection as parent via GridContainment
    let parents = ResourceType::Grid.parent_types();
    assert_eq!(parents.len(), 1);
    assert_eq!(parents[0].0, ResourceType::Collection);
    assert_eq!(parents[0].1, RelationshipType::GridContainment);

    // Collection has Workspace as parent via CollectionContainment
    let parents = ResourceType::Collection.parent_types();
    assert_eq!(parents.len(), 1);
    assert_eq!(parents[0].0, ResourceType::Workspace);
    assert_eq!(parents[0].1, RelationshipType::CollectionContainment);

    // Workspace has Portfolio as parent via WorkspaceContainment
    let parents = ResourceType::Workspace.parent_types();
    assert_eq!(parents.len(), 1);
    assert_eq!(parents[0].0, ResourceType::Portfolio);
    assert_eq!(parents[0].1, RelationshipType::WorkspaceContainment);

    // Portfolio is a leaf node - no parents
    let parents = ResourceType::Portfolio.parent_types();
    assert_eq!(parents.len(), 0);
}

#[test]
fn test_hierarchy_traversal() {
    // Test we can walk the hierarchy from Grid to Portfolio
    let mut current = ResourceType::Grid;
    let mut path = vec![current];

    while let Some(&(parent, _)) = current.parent_types().first() {
        path.push(parent);
        current = parent;
    }

    assert_eq!(path.len(), 4);
    assert_eq!(path[0], ResourceType::Grid);
    assert_eq!(path[1], ResourceType::Collection);
    assert_eq!(path[2], ResourceType::Workspace);
    assert_eq!(path[3], ResourceType::Portfolio);
}
