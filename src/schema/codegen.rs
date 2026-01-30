// Code generation for schema types
// Generates Rust enums and functions from schema at build time

use super::types::{EntityCategory, Schema};

/// Generate complete schema types module
pub fn generate_schema_code(schema: &Schema) -> String {
    let mut code = String::new();

    // Header
    code.push_str("// AUTO-GENERATED CODE - DO NOT EDIT\n");
    code.push_str("// Generated from schema.yaml\n\n");
    code.push_str("#![allow(dead_code)]\n\n");

    // Generate principal enum
    code.push_str(&generate_principal_enum(schema));
    code.push_str("\n\n");

    // Generate resource enum
    code.push_str(&generate_resource_enum(schema));
    code.push_str("\n\n");

    // Generate storage strategy enum
    code.push_str(&generate_storage_strategy_enum());
    code.push_str("\n\n");

    // Generate relationship enum
    code.push_str(&generate_relationship_enum(schema));
    code.push_str("\n\n");

    // Generate relationship lookup function
    code.push_str(&generate_relationship_lookup(schema));
    code.push_str("\n");

    code
}

/// Generate PrincipalType enum
pub fn generate_principal_enum(schema: &Schema) -> String {
    let principals: Vec<_> = schema
        .entity_types
        .iter()
        .filter(|e| e.category == EntityCategory::Principal)
        .collect();

    if principals.is_empty() {
        return String::new();
    }

    let mut code = String::new();

    // Enum definition
    code.push_str("/// Principal entity types\n");
    code.push_str("#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]\n");
    code.push_str("#[repr(u8)]\n");
    code.push_str("pub enum PrincipalType {\n");

    for (idx, entity) in principals.iter().enumerate() {
        let variant = to_pascal_case(&entity.name);
        code.push_str(&format!("    {} = {},\n", variant, idx));
    }

    code.push_str("}\n\n");

    // Implementation
    code.push_str("impl PrincipalType {\n");

    // NAMES constant
    code.push_str("    pub const NAMES: &'static [&'static str] = &[");
    for (idx, entity) in principals.iter().enumerate() {
        if idx > 0 {
            code.push_str(", ");
        }
        code.push_str(&format!("\"{}\"", entity.name));
    }
    code.push_str("];\n\n");

    // as_str method
    code.push_str("    #[inline(always)]\n");
    code.push_str("    pub const fn as_str(self) -> &'static str {\n");
    code.push_str("        Self::NAMES[self as usize]\n");
    code.push_str("    }\n\n");

    // from_str method
    code.push_str("    #[inline(always)]\n");
    code.push_str("    pub fn from_str(s: &str) -> Option<Self> {\n");
    code.push_str("        match s {\n");
    for entity in &principals {
        let variant = to_pascal_case(&entity.name);
        code.push_str(&format!("            \"{}\" => Some(Self::{}),\n", entity.name, variant));
    }
    code.push_str("            _ => None,\n");
    code.push_str("        }\n");
    code.push_str("    }\n\n");

    // uses_aggregates method
    code.push_str("    #[inline(always)]\n");
    code.push_str("    pub const fn uses_aggregates(self) -> bool {\n");
    code.push_str("        match self {\n");
    for entity in &principals {
        let variant = to_pascal_case(&entity.name);
        code.push_str(&format!(
            "            Self::{} => {},\n",
            variant, entity.uses_aggregates
        ));
    }
    code.push_str("        }\n");
    code.push_str("    }\n");

    code.push_str("}\n");

    code
}

/// Generate ResourceType enum
pub fn generate_resource_enum(schema: &Schema) -> String {
    let resources: Vec<_> = schema
        .entity_types
        .iter()
        .filter(|e| e.category == EntityCategory::Resource)
        .collect();

    if resources.is_empty() {
        return String::new();
    }

    let mut code = String::new();

    // Enum definition
    code.push_str("/// Resource entity types\n");
    code.push_str("#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]\n");
    code.push_str("#[repr(u8)]\n");
    code.push_str("pub enum ResourceType {\n");

    for (idx, entity) in resources.iter().enumerate() {
        let variant = to_pascal_case(&entity.name);
        code.push_str(&format!("    {} = {},\n", variant, idx));
    }

    code.push_str("}\n\n");

    // Implementation
    code.push_str("impl ResourceType {\n");

    // NAMES constant
    code.push_str("    pub const NAMES: &'static [&'static str] = &[");
    for (idx, entity) in resources.iter().enumerate() {
        if idx > 0 {
            code.push_str(", ");
        }
        code.push_str(&format!("\"{}\"", entity.name));
    }
    code.push_str("];\n\n");

    // as_str method
    code.push_str("    #[inline(always)]\n");
    code.push_str("    pub const fn as_str(self) -> &'static str {\n");
    code.push_str("        Self::NAMES[self as usize]\n");
    code.push_str("    }\n\n");

    // from_str method
    code.push_str("    #[inline(always)]\n");
    code.push_str("    pub fn from_str(s: &str) -> Option<Self> {\n");
    code.push_str("        match s {\n");
    for entity in &resources {
        let variant = to_pascal_case(&entity.name);
        code.push_str(&format!("            \"{}\" => Some(Self::{}),\n", entity.name, variant));

        // Handle aliases
        for alias in &entity.aliases {
            code.push_str(&format!("            \"{}\" => Some(Self::{}),\n", alias, variant));
        }
    }
    code.push_str("            _ => None,\n");
    code.push_str("        }\n");
    code.push_str("    }\n");

    code.push_str("}\n");

    code
}

/// Generate StorageStrategy enum (always the same)
fn generate_storage_strategy_enum() -> String {
    r#"/// Storage strategy for relationships
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum StorageStrategy {
    Set,
    Bitmap,
}"#
    .to_string()
}

/// Generate RelationshipType enum
pub fn generate_relationship_enum(schema: &Schema) -> String {
    if schema.relationships.is_empty() {
        return String::new();
    }

    let mut code = String::new();

    // Enum definition
    code.push_str("/// Relationship types\n");
    code.push_str("#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]\n");
    code.push_str("#[repr(u8)]\n");
    code.push_str("pub enum RelationshipType {\n");

    for (idx, relationship) in schema.relationships.iter().enumerate() {
        let variant = to_pascal_case(&relationship.name);
        code.push_str(&format!("    {} = {},\n", variant, idx));
    }

    code.push_str("}\n\n");

    // Implementation
    code.push_str("impl RelationshipType {\n");

    // storage_strategy method
    code.push_str("    #[inline(always)]\n");
    code.push_str("    pub const fn storage_strategy(self) -> StorageStrategy {\n");
    code.push_str("        match self {\n");
    for relationship in &schema.relationships {
        let variant = to_pascal_case(&relationship.name);
        let strategy = match relationship.storage_strategy {
            super::types::StorageStrategy::Set => "StorageStrategy::Set",
            super::types::StorageStrategy::Bitmap => "StorageStrategy::Bitmap",
        };
        code.push_str(&format!("            Self::{} => {},\n", variant, strategy));
    }
    code.push_str("        }\n");
    code.push_str("    }\n\n");

    // uses_aggregates method
    code.push_str("    #[inline(always)]\n");
    code.push_str("    pub const fn uses_aggregates(self) -> bool {\n");
    code.push_str("        match self {\n");
    for relationship in &schema.relationships {
        let variant = to_pascal_case(&relationship.name);
        code.push_str(&format!(
            "            Self::{} => {},\n",
            variant, relationship.uses_aggregates
        ));
    }
    code.push_str("        }\n");
    code.push_str("    }\n\n");

    // is_bidirectional method
    code.push_str("    #[inline(always)]\n");
    code.push_str("    pub const fn is_bidirectional(self) -> bool {\n");
    code.push_str("        match self {\n");
    for relationship in &schema.relationships {
        let variant = to_pascal_case(&relationship.name);
        code.push_str(&format!(
            "            Self::{} => {},\n",
            variant, relationship.bidirectional
        ));
    }
    code.push_str("        }\n");
    code.push_str("    }\n");

    code.push_str("}\n");

    code
}

/// Generate relationship lookup function
pub fn generate_relationship_lookup(schema: &Schema) -> String {
    if schema.relationships.is_empty() {
        return String::new();
    }

    let mut code = String::new();

    code.push_str("/// Lookup relationship type for a given principal-resource pair\n");
    code.push_str("#[inline(always)]\n");
    code.push_str("pub const fn lookup_relationship(\n");
    code.push_str("    principal: PrincipalType,\n");
    code.push_str("    resource: ResourceType,\n");
    code.push_str(") -> Option<RelationshipType> {\n");
    code.push_str("    match (principal, resource) {\n");

    // Generate all valid (principal, resource) → relationship mappings
    for relationship in &schema.relationships {
        let rel_variant = to_pascal_case(&relationship.name);

        for subject_type in &relationship.subject_types {
            for resource_type in &relationship.resource_types {
                let subject_variant = to_pascal_case(subject_type);
                let resource_variant = to_pascal_case(resource_type);

                code.push_str(&format!(
                    "        (PrincipalType::{}, ResourceType::{}) => Some(RelationshipType::{}),\n",
                    subject_variant, resource_variant, rel_variant
                ));
            }
        }
    }

    code.push_str("        _ => None,\n");
    code.push_str("    }\n");
    code.push_str("}\n");

    code
}

/// Convert snake_case to PascalCase
fn to_pascal_case(s: &str) -> String {
    s.split('_')
        .map(|word| {
            let mut chars = word.chars();
            match chars.next() {
                None => String::new(),
                Some(first) => first.to_uppercase().chain(chars).collect(),
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::schema::types::{EntityType, EntityCategory};

    fn create_test_schema() -> Schema {
        use crate::schema::types::{Relationship, StorageStrategy};

        Schema {
            version: "1.0".to_string(),
            chunk_size: 100000,
            entity_types: vec![
                EntityType {
                    name: "user".to_string(),
                    category: EntityCategory::Principal,
                    uses_aggregates: true,
                    aliases: vec![],
                },
                EntityType {
                    name: "group".to_string(),
                    category: EntityCategory::Principal,
                    uses_aggregates: false,
                    aliases: vec![],
                },
                EntityType {
                    name: "document".to_string(),
                    category: EntityCategory::Resource,
                    uses_aggregates: false,
                    aliases: vec![],
                },
                EntityType {
                    name: "folder".to_string(),
                    category: EntityCategory::Resource,
                    uses_aggregates: false,
                    aliases: vec![],
                },
            ],
            relationships: vec![
                Relationship {
                    name: "membership".to_string(),
                    subject_types: vec!["user".to_string()],
                    resource_types: vec!["group".to_string()],
                    storage_strategy: StorageStrategy::Set,
                    bidirectional: false,
                    uses_aggregates: false,
                },
                Relationship {
                    name: "access".to_string(),
                    subject_types: vec!["user".to_string(), "group".to_string()],
                    resource_types: vec!["document".to_string(), "folder".to_string()],
                    storage_strategy: StorageStrategy::Bitmap,
                    bidirectional: true,
                    uses_aggregates: true,
                },
            ],
            principal_expansion: None,
            resource_hierarchy: None,
        }
    }

    #[test]
    fn test_to_pascal_case() {
        assert_eq!(to_pascal_case("user"), "User");
        assert_eq!(to_pascal_case("user_group"), "UserGroup");
        assert_eq!(to_pascal_case("my_entity_type"), "MyEntityType");
        assert_eq!(to_pascal_case("document"), "Document");
    }

    #[test]
    fn test_generate_principal_enum() {
        let schema = create_test_schema();
        let code = generate_principal_enum(&schema);

        // Check enum definition
        assert!(code.contains("pub enum PrincipalType"));
        assert!(code.contains("#[repr(u8)]"));
        assert!(code.contains("User = 0"));
        assert!(code.contains("Group = 1"));

        // Check NAMES constant
        assert!(code.contains("pub const NAMES"));
        assert!(code.contains("\"user\""));
        assert!(code.contains("\"group\""));

        // Check as_str method
        assert!(code.contains("pub const fn as_str"));
        assert!(code.contains("Self::NAMES[self as usize]"));

        // Check from_str method
        assert!(code.contains("pub fn from_str"));
        assert!(code.contains("\"user\" => Some(Self::User)"));
        assert!(code.contains("\"group\" => Some(Self::Group)"));

        // Check uses_aggregates method
        assert!(code.contains("pub const fn uses_aggregates"));
        assert!(code.contains("Self::User => true"));
        assert!(code.contains("Self::Group => false"));
    }

    #[test]
    fn test_generate_resource_enum() {
        let schema = create_test_schema();
        let code = generate_resource_enum(&schema);

        // Check enum definition
        assert!(code.contains("pub enum ResourceType"));
        assert!(code.contains("#[repr(u8)]"));
        assert!(code.contains("Document = 0"));
        assert!(code.contains("Folder = 1"));

        // Check NAMES constant
        assert!(code.contains("pub const NAMES"));
        assert!(code.contains("\"document\""));
        assert!(code.contains("\"folder\""));

        // Check as_str method
        assert!(code.contains("pub const fn as_str"));

        // Check from_str method
        assert!(code.contains("pub fn from_str"));
        assert!(code.contains("\"document\" => Some(Self::Document)"));
        assert!(code.contains("\"folder\" => Some(Self::Folder)"));
    }

    #[test]
    fn test_enum_handles_aliases() {
        let mut schema = create_test_schema();
        // Add alias for document
        schema.entity_types[2].aliases = vec!["doc".to_string()];

        let code = generate_resource_enum(&schema);

        // Check alias is mapped
        assert!(code.contains("\"doc\" => Some(Self::Document)"));
        assert!(code.contains("\"document\" => Some(Self::Document)"));
    }

    #[test]
    fn test_generate_complete_code() {
        let schema = create_test_schema();
        let code = generate_schema_code(&schema);

        // Check header
        assert!(code.contains("AUTO-GENERATED CODE"));
        assert!(code.contains("Generated from schema.yaml"));

        // Check both enums are present
        assert!(code.contains("pub enum PrincipalType"));
        assert!(code.contains("pub enum ResourceType"));
        assert!(code.contains("pub enum StorageStrategy"));

        // Verify it's valid Rust-ish (basic check)
        assert!(code.contains("impl PrincipalType"));
        assert!(code.contains("impl ResourceType"));
    }

    #[test]
    fn test_empty_principals() {
        let schema = Schema {
            version: "1.0".to_string(),
            chunk_size: 100000,
            entity_types: vec![EntityType {
                name: "document".to_string(),
                category: EntityCategory::Resource,
                uses_aggregates: false,
                aliases: vec![],
            }],
            relationships: vec![],
            principal_expansion: None,
            resource_hierarchy: None,
        };

        let code = generate_principal_enum(&schema);
        assert_eq!(code, ""); // Should return empty string if no principals
    }

    #[test]
    fn test_empty_resources() {
        let schema = Schema {
            version: "1.0".to_string(),
            chunk_size: 100000,
            entity_types: vec![EntityType {
                name: "user".to_string(),
                category: EntityCategory::Principal,
                uses_aggregates: false,
                aliases: vec![],
            }],
            relationships: vec![],
            principal_expansion: None,
            resource_hierarchy: None,
        };

        let code = generate_resource_enum(&schema);
        assert_eq!(code, ""); // Should return empty string if no resources
    }

    #[test]
    fn test_snake_case_entity_names() {
        let schema = Schema {
            version: "1.0".to_string(),
            chunk_size: 100000,
            entity_types: vec![
                EntityType {
                    name: "user_account".to_string(),
                    category: EntityCategory::Principal,
                    uses_aggregates: false,
                    aliases: vec![],
                },
                EntityType {
                    name: "project_folder".to_string(),
                    category: EntityCategory::Resource,
                    uses_aggregates: false,
                    aliases: vec![],
                },
            ],
            relationships: vec![],
            principal_expansion: None,
            resource_hierarchy: None,
        };

        let principal_code = generate_principal_enum(&schema);
        assert!(principal_code.contains("UserAccount = 0"));
        assert!(principal_code.contains("\"user_account\" => Some(Self::UserAccount)"));

        let resource_code = generate_resource_enum(&schema);
        assert!(resource_code.contains("ProjectFolder = 0"));
        assert!(resource_code.contains("\"project_folder\" => Some(Self::ProjectFolder)"));
    }

    #[test]
    fn test_generate_relationship_enum() {
        let schema = create_test_schema();
        let code = generate_relationship_enum(&schema);

        // Check enum definition
        assert!(code.contains("pub enum RelationshipType"));
        assert!(code.contains("#[repr(u8)]"));
        assert!(code.contains("Membership = 0"));
        assert!(code.contains("Access = 1"));

        // Check storage_strategy method
        assert!(code.contains("pub const fn storage_strategy"));
        assert!(code.contains("Self::Membership => StorageStrategy::Set"));
        assert!(code.contains("Self::Access => StorageStrategy::Bitmap"));

        // Check uses_aggregates method
        assert!(code.contains("pub const fn uses_aggregates"));
        assert!(code.contains("Self::Membership => false"));
        assert!(code.contains("Self::Access => true"));

        // Check is_bidirectional method
        assert!(code.contains("pub const fn is_bidirectional"));
        assert!(code.contains("Self::Membership => false"));
        assert!(code.contains("Self::Access => true"));
    }

    #[test]
    fn test_generate_relationship_lookup() {
        let schema = create_test_schema();
        let code = generate_relationship_lookup(&schema);

        // Check function signature
        assert!(code.contains("pub const fn lookup_relationship"));
        assert!(code.contains("principal: PrincipalType"));
        assert!(code.contains("resource: ResourceType"));

        // Check membership relationship
        assert!(code.contains("(PrincipalType::User, ResourceType::Group) => Some(RelationshipType::Membership)"));

        // Check access relationships (2 principals × 2 resources = 4 mappings)
        assert!(code.contains("(PrincipalType::User, ResourceType::Document) => Some(RelationshipType::Access)"));
        assert!(code.contains("(PrincipalType::User, ResourceType::Folder) => Some(RelationshipType::Access)"));
        assert!(code.contains("(PrincipalType::Group, ResourceType::Document) => Some(RelationshipType::Access)"));
        assert!(code.contains("(PrincipalType::Group, ResourceType::Folder) => Some(RelationshipType::Access)"));

        // Check default case
        assert!(code.contains("_ => None"));
    }

    #[test]
    fn test_relationship_lookup_handles_multiple_pairs() {
        use crate::schema::types::{Relationship, StorageStrategy};

        let schema = Schema {
            version: "1.0".to_string(),
            chunk_size: 100000,
            entity_types: vec![
                EntityType {
                    name: "user".to_string(),
                    category: EntityCategory::Principal,
                    uses_aggregates: false,
                    aliases: vec![],
                },
                EntityType {
                    name: "doc_a".to_string(),
                    category: EntityCategory::Resource,
                    uses_aggregates: false,
                    aliases: vec![],
                },
                EntityType {
                    name: "doc_b".to_string(),
                    category: EntityCategory::Resource,
                    uses_aggregates: false,
                    aliases: vec![],
                },
            ],
            relationships: vec![Relationship {
                name: "access".to_string(),
                subject_types: vec!["user".to_string()],
                resource_types: vec!["doc_a".to_string(), "doc_b".to_string()],
                storage_strategy: StorageStrategy::Bitmap,
                bidirectional: true,
                uses_aggregates: false,
            }],
            principal_expansion: None,
            resource_hierarchy: None,
        };

        let code = generate_relationship_lookup(&schema);

        // Both mappings should exist
        assert!(code.contains("(PrincipalType::User, ResourceType::DocA) => Some(RelationshipType::Access)"));
        assert!(code.contains("(PrincipalType::User, ResourceType::DocB) => Some(RelationshipType::Access)"));
    }

    #[test]
    fn test_empty_relationships() {
        let mut schema = create_test_schema();
        schema.relationships = vec![];

        let code = generate_relationship_enum(&schema);
        assert_eq!(code, "");

        let lookup_code = generate_relationship_lookup(&schema);
        assert_eq!(lookup_code, "");
    }

    #[test]
    fn test_complete_code_with_relationships() {
        let schema = create_test_schema();
        let code = generate_schema_code(&schema);

        // Check all components are present
        assert!(code.contains("pub enum PrincipalType"));
        assert!(code.contains("pub enum ResourceType"));
        assert!(code.contains("pub enum StorageStrategy"));
        assert!(code.contains("pub enum RelationshipType"));
        assert!(code.contains("pub const fn lookup_relationship"));
    }
}
