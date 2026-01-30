// Check generated assembly for CPU efficiency
// Run with: cargo rustc --example check_assembly --release -- --emit asm

include!(concat!(env!("OUT_DIR"), "/schema_types.rs"));

#[inline(never)]
pub fn test_principal_to_resource_lookup(p: PrincipalType, r: ResourceType) -> Option<RelationshipType> {
    lookup_principal_to_resource(p, r)
}

#[inline(never)]
pub fn test_principal_to_principal_lookup(p1: PrincipalType, p2: PrincipalType) -> Option<RelationshipType> {
    lookup_principal_to_principal(p1, p2)
}

fn main() {
    // Prevent dead code elimination
    let p = PrincipalType::User;
    let r = ResourceType::Grid;

    if let Some(rel) = test_principal_to_resource_lookup(p, r) {
        println!("Relationship: {:?}", rel);
    }

    let p2 = PrincipalType::Group;
    if let Some(rel) = test_principal_to_principal_lookup(p, p2) {
        println!("Relationship: {:?}", rel);
    }
}
