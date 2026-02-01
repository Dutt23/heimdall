pub mod api;
pub mod cache;
pub mod config;
pub mod id_resolver;
pub mod models;
pub mod schema;

// Generated schema types (from build.rs)
pub mod generated {
    //! Auto-generated schema types
    //!
    //! These types are generated at compile time from schema.yaml
    //! and provide zero-cost, type-safe entity and relationship lookups.

    include!(concat!(env!("OUT_DIR"), "/schema_types.rs"));
}

// Re-export generated types for convenience
pub use generated::{
    PrincipalType,
    ResourceType,
    RelationshipType,
    StorageStrategy,
    ReachabilityPaths,
    REACHABILITY_TABLE,
    lookup_principal_to_principal,
    lookup_principal_to_resource,
    lookup_resource_to_resource,
};
