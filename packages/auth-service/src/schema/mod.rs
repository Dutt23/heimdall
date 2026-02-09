// Schema module for code generation
// Parses schema.yaml and generates Rust code at build time

pub mod codegen;
pub mod types;
pub mod validator;

pub use codegen::generate_schema_code;
pub use types::{
    EntityCategory, EntityType, ParentRelation, PrincipalExpansion, Relationship,
    ResourceHierarchy, Schema, StorageStrategy,
};

pub use validator::{validate_schema, ValidationError};
