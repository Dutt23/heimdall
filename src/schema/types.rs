// Schema type definitions for code generation
// This module defines the data structures that represent a Heimdall schema

use serde::{Deserialize, Serialize};

/// Top-level schema configuration
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Schema {
    pub version: String,
    pub chunk_size: u32,
    pub entity_types: Vec<EntityType>,
    pub relationships: Vec<Relationship>,
    pub principal_expansion: Option<Vec<PrincipalExpansion>>,
    pub resource_hierarchy: Option<Vec<ResourceHierarchy>>,
}

/// An entity type (principal or resource)
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct EntityType {
    pub name: String,
    pub category: EntityCategory,
    #[serde(default)]
    pub uses_aggregates: bool,
    #[serde(default)]
    pub aliases: Vec<String>,
}

/// Entity category: Principal or Resource
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum EntityCategory {
    Principal,
    Resource,
}

/// A relationship between entity types
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Relationship {
    pub name: String,
    pub subject_types: Vec<String>,
    pub resource_types: Vec<String>,
    pub storage_strategy: StorageStrategy,
    #[serde(default)]
    pub bidirectional: bool,
    #[serde(default)]
    pub uses_aggregates: bool,
}

/// Storage strategy for relationships
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum StorageStrategy {
    Set,
    Bitmap,
}

/// Principal expansion rule (e.g., user expands to groups)
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct PrincipalExpansion {
    pub from: String,
    pub to: String,
    pub via_relationship: String,
}

/// Resource hierarchy rule (e.g., grid belongs to collection)
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ResourceHierarchy {
    pub child: String,
    pub parents: Vec<ParentRelation>,
}

/// Parent relationship in hierarchy
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ParentRelation {
    #[serde(rename = "type")]
    pub parent_type: String,
    pub via_relationship: String,
}

impl Schema {
    /// Parse schema from YAML string
    pub fn from_yaml(yaml: &str) -> Result<Self, String> {
        serde_yaml::from_str(yaml).map_err(|e| format!("Failed to parse schema: {}", e))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_simple_schema() {
        let yaml = r#"
version: "1.0"
chunk_size: 100000
entity_types:
  - name: "user"
    category: "principal"
    uses_aggregates: true
  - name: "document"
    category: "resource"
relationships:
  - name: "access"
    subject_types: ["user"]
    resource_types: ["document"]
    storage_strategy: "bitmap"
    bidirectional: true
    uses_aggregates: true
"#;

        let schema = Schema::from_yaml(yaml).expect("Failed to parse schema");

        assert_eq!(schema.version, "1.0");
        assert_eq!(schema.chunk_size, 100000);
        assert_eq!(schema.entity_types.len(), 2);
        assert_eq!(schema.relationships.len(), 1);

        // Check entity types
        assert_eq!(schema.entity_types[0].name, "user");
        assert_eq!(schema.entity_types[0].category, EntityCategory::Principal);
        assert_eq!(schema.entity_types[0].uses_aggregates, true);

        assert_eq!(schema.entity_types[1].name, "document");
        assert_eq!(schema.entity_types[1].category, EntityCategory::Resource);

        // Check relationship
        let rel = &schema.relationships[0];
        assert_eq!(rel.name, "access");
        assert_eq!(rel.subject_types, vec!["user"]);
        assert_eq!(rel.resource_types, vec!["document"]);
        assert_eq!(rel.storage_strategy, StorageStrategy::Bitmap);
        assert_eq!(rel.bidirectional, true);
        assert_eq!(rel.uses_aggregates, true);
    }

    #[test]
    fn test_parse_entity_types() {
        let yaml = r#"
version: "1.0"
chunk_size: 100000
entity_types:
  - name: "user"
    category: "principal"
  - name: "group"
    category: "principal"
    uses_aggregates: false
  - name: "grid"
    category: "resource"
    aliases: ["dashboard"]
relationships: []
"#;

        let schema = Schema::from_yaml(yaml).expect("Failed to parse schema");

        assert_eq!(schema.entity_types.len(), 3);

        // Check defaults
        assert_eq!(schema.entity_types[0].uses_aggregates, false);
        assert_eq!(schema.entity_types[0].aliases.len(), 0);

        // Check explicit values
        assert_eq!(schema.entity_types[1].uses_aggregates, false);

        // Check aliases
        assert_eq!(schema.entity_types[2].aliases, vec!["dashboard"]);
    }

    #[test]
    fn test_parse_relationships() {
        let yaml = r#"
version: "1.0"
chunk_size: 100000
entity_types:
  - name: "user"
    category: "principal"
  - name: "group"
    category: "principal"
relationships:
  - name: "membership"
    subject_types: ["user"]
    resource_types: ["group"]
    storage_strategy: "set"
  - name: "grants"
    subject_types: ["user", "group"]
    resource_types: ["document"]
    storage_strategy: "bitmap"
    bidirectional: true
    uses_aggregates: true
"#;

        let schema = Schema::from_yaml(yaml).expect("Failed to parse schema");

        assert_eq!(schema.relationships.len(), 2);

        // First relationship - check defaults
        let membership = &schema.relationships[0];
        assert_eq!(membership.storage_strategy, StorageStrategy::Set);
        assert_eq!(membership.bidirectional, false);
        assert_eq!(membership.uses_aggregates, false);

        // Second relationship - multiple subject types
        let grants = &schema.relationships[1];
        assert_eq!(grants.subject_types.len(), 2);
        assert_eq!(grants.bidirectional, true);
        assert_eq!(grants.uses_aggregates, true);
    }

    #[test]
    fn test_parse_with_expansion_and_hierarchy() {
        let yaml = r#"
version: "1.0"
chunk_size: 100000
entity_types:
  - name: "user"
    category: "principal"
  - name: "group"
    category: "principal"
  - name: "document"
    category: "resource"
  - name: "folder"
    category: "resource"
relationships:
  - name: "membership"
    subject_types: ["user"]
    resource_types: ["group"]
    storage_strategy: "set"
principal_expansion:
  - from: "user"
    to: "group"
    via_relationship: "membership"
resource_hierarchy:
  - child: "document"
    parents:
      - type: "folder"
        via_relationship: "containment"
"#;

        let schema = Schema::from_yaml(yaml).expect("Failed to parse schema");

        // Check principal expansion
        assert!(schema.principal_expansion.is_some());
        let expansion = schema.principal_expansion.as_ref().unwrap();
        assert_eq!(expansion.len(), 1);
        assert_eq!(expansion[0].from, "user");
        assert_eq!(expansion[0].to, "group");
        assert_eq!(expansion[0].via_relationship, "membership");

        // Check resource hierarchy
        assert!(schema.resource_hierarchy.is_some());
        let hierarchy = schema.resource_hierarchy.as_ref().unwrap();
        assert_eq!(hierarchy.len(), 1);
        assert_eq!(hierarchy[0].child, "document");
        assert_eq!(hierarchy[0].parents.len(), 1);
        assert_eq!(hierarchy[0].parents[0].parent_type, "folder");
        assert_eq!(hierarchy[0].parents[0].via_relationship, "containment");
    }

    #[test]
    fn test_invalid_schema_fails() {
        let yaml = r#"
version: "1.0"
invalid_field: "should fail"
"#;

        let result = Schema::from_yaml(yaml);
        assert!(result.is_err());
    }

    #[test]
    fn test_invalid_category_fails() {
        let yaml = r#"
version: "1.0"
chunk_size: 100000
entity_types:
  - name: "user"
    category: "invalid_category"
relationships: []
"#;

        let result = Schema::from_yaml(yaml);
        assert!(result.is_err());
    }

    #[test]
    fn test_invalid_storage_strategy_fails() {
        let yaml = r#"
version: "1.0"
chunk_size: 100000
entity_types:
  - name: "user"
    category: "principal"
relationships:
  - name: "test"
    subject_types: ["user"]
    resource_types: ["user"]
    storage_strategy: "invalid_strategy"
"#;

        let result = Schema::from_yaml(yaml);
        assert!(result.is_err());
    }
}
