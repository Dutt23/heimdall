// Schema module - re-exports from the shared heimdall-schema-gen crate.
// The parsing, validation, and code generation logic lives there so it can
// be shared between this lib and build.rs without duplication.

pub use heimdall_schema_gen::{
    generate_code, generate_schema_code, validate_schema, EntityCategory, EntityType,
    ParentRelation, PrincipalExpansion, Relationship, ResourceHierarchy, Schema,
    SchemaValidator, StorageStrategy, ValidationError,
};
