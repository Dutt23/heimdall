// heimdall-schema-gen: shared schema parsing, validation, and code generation.
// Used by both the auth-service build script (build-dependency) and the
// auth-service library (regular dependency) to avoid duplicating the
// schema codegen logic in two divergent places.

pub mod codegen;
pub mod types;
pub mod validator;

pub use codegen::{generate_code, generate_schema_code};
pub use types::{
    EntityCategory, EntityType, ParentRelation, PrincipalExpansion, Relationship,
    ResourceHierarchy, Schema, StorageStrategy,
};
pub use validator::{validate_schema, SchemaValidator, ValidationError};
