// Schema validation - ensures schema is internally consistent

use super::types::{Schema, StorageStrategy};
use std::collections::{HashSet, HashMap};

#[derive(Debug, Clone, PartialEq)]
pub enum ValidationError {
    UnknownEntityType {
        entity_type: String,
        context: String,
    },
    DuplicateEntityName {
        name: String,
    },
    CircularHierarchy {
        path: Vec<String>,
    },
    InvalidRelationshipConfig {
        relationship_name: String,
        reason: String,
    },
    UnknownRelationship {
        relationship_name: String,
        context: String,
    },
}

impl std::fmt::Display for ValidationError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ValidationError::UnknownEntityType { entity_type, context } => {
                write!(f, "Unknown entity type '{}' referenced in {}", entity_type, context)
            }
            ValidationError::DuplicateEntityName { name } => {
                write!(f, "Duplicate entity name '{}'", name)
            }
            ValidationError::CircularHierarchy { path } => {
                write!(f, "Circular hierarchy detected: {}", path.join(" -> "))
            }
            ValidationError::InvalidRelationshipConfig { relationship_name, reason } => {
                write!(f, "Invalid configuration for relationship '{}': {}", relationship_name, reason)
            }
            ValidationError::UnknownRelationship { relationship_name, context } => {
                write!(f, "Unknown relationship '{}' referenced in {}", relationship_name, context)
            }
        }
    }
}

impl std::error::Error for ValidationError {}

pub struct SchemaValidator<'a> {
    schema: &'a Schema,
    entity_names: HashSet<String>,
    relationship_names: HashSet<String>,
}

impl<'a> SchemaValidator<'a> {
    pub fn new(schema: &'a Schema) -> Self {
        Self {
            schema,
            entity_names: HashSet::new(),
            relationship_names: HashSet::new(),
        }
    }

    /// Validate the entire schema
    pub fn validate(&mut self) -> Result<(), Vec<ValidationError>> {
        let mut errors = Vec::new();

        // Collect entity and relationship names
        self.collect_names();

        // Run all validation checks
        if let Err(mut e) = self.validate_duplicate_entities() {
            errors.append(&mut e);
        }

        if let Err(mut e) = self.validate_relationships() {
            errors.append(&mut e);
        }

        if let Err(mut e) = self.validate_principal_expansion() {
            errors.append(&mut e);
        }

        if let Err(mut e) = self.validate_resource_hierarchy() {
            errors.append(&mut e);
        }

        if errors.is_empty() {
            Ok(())
        } else {
            Err(errors)
        }
    }

    fn collect_names(&mut self) {
        for entity in &self.schema.entity_types {
            self.entity_names.insert(entity.name.clone());
        }

        for relationship in &self.schema.relationships {
            self.relationship_names.insert(relationship.name.clone());
        }
    }

    fn validate_duplicate_entities(&self) -> Result<(), Vec<ValidationError>> {
        let mut seen = HashSet::new();
        let mut errors = Vec::new();

        for entity in &self.schema.entity_types {
            if !seen.insert(entity.name.clone()) {
                errors.push(ValidationError::DuplicateEntityName {
                    name: entity.name.clone(),
                });
            }
        }

        if errors.is_empty() {
            Ok(())
        } else {
            Err(errors)
        }
    }

    fn validate_relationships(&self) -> Result<(), Vec<ValidationError>> {
        let mut errors = Vec::new();

        for relationship in &self.schema.relationships {
            // Check subject types exist
            for subject_type in &relationship.subject_types {
                if !self.entity_names.contains(subject_type) {
                    errors.push(ValidationError::UnknownEntityType {
                        entity_type: subject_type.clone(),
                        context: format!("relationship '{}' subject_types", relationship.name),
                    });
                }
            }

            // Check resource types exist
            for resource_type in &relationship.resource_types {
                if !self.entity_names.contains(resource_type) {
                    errors.push(ValidationError::UnknownEntityType {
                        entity_type: resource_type.clone(),
                        context: format!("relationship '{}' resource_types", relationship.name),
                    });
                }
            }

            // Validate configuration constraints
            if relationship.storage_strategy == StorageStrategy::Set && relationship.uses_aggregates {
                errors.push(ValidationError::InvalidRelationshipConfig {
                    relationship_name: relationship.name.clone(),
                    reason: "SET storage strategy cannot use aggregates (aggregates require bitmaps)".to_string(),
                });
            }

            // Aggregates should only be used with bidirectional relationships
            if relationship.uses_aggregates && !relationship.bidirectional {
                errors.push(ValidationError::InvalidRelationshipConfig {
                    relationship_name: relationship.name.clone(),
                    reason: "Aggregates require bidirectional relationships".to_string(),
                });
            }
        }

        if errors.is_empty() {
            Ok(())
        } else {
            Err(errors)
        }
    }

    fn validate_principal_expansion(&self) -> Result<(), Vec<ValidationError>> {
        let mut errors = Vec::new();

        if let Some(expansions) = &self.schema.principal_expansion {
            for expansion in expansions {
                // Check 'from' entity exists
                if !self.entity_names.contains(&expansion.from) {
                    errors.push(ValidationError::UnknownEntityType {
                        entity_type: expansion.from.clone(),
                        context: "principal_expansion 'from'".to_string(),
                    });
                }

                // Check 'to' entity exists
                if !self.entity_names.contains(&expansion.to) {
                    errors.push(ValidationError::UnknownEntityType {
                        entity_type: expansion.to.clone(),
                        context: "principal_expansion 'to'".to_string(),
                    });
                }

                // Check relationship exists
                if !self.relationship_names.contains(&expansion.via_relationship) {
                    errors.push(ValidationError::UnknownRelationship {
                        relationship_name: expansion.via_relationship.clone(),
                        context: "principal_expansion".to_string(),
                    });
                }
            }
        }

        if errors.is_empty() {
            Ok(())
        } else {
            Err(errors)
        }
    }

    fn validate_resource_hierarchy(&self) -> Result<(), Vec<ValidationError>> {
        let mut errors = Vec::new();

        if let Some(hierarchies) = &self.schema.resource_hierarchy {
            // Build adjacency list for cycle detection
            let mut graph: HashMap<String, Vec<String>> = HashMap::new();

            for hierarchy in hierarchies {
                // Check child entity exists
                if !self.entity_names.contains(&hierarchy.child) {
                    errors.push(ValidationError::UnknownEntityType {
                        entity_type: hierarchy.child.clone(),
                        context: "resource_hierarchy 'child'".to_string(),
                    });
                    continue;
                }

                for parent in &hierarchy.parents {
                    // Check parent entity exists
                    if !self.entity_names.contains(&parent.parent_type) {
                        errors.push(ValidationError::UnknownEntityType {
                            entity_type: parent.parent_type.clone(),
                            context: format!("resource_hierarchy for '{}'", hierarchy.child),
                        });
                    }

                    // Check relationship exists
                    if !self.relationship_names.contains(&parent.via_relationship) {
                        errors.push(ValidationError::UnknownRelationship {
                            relationship_name: parent.via_relationship.clone(),
                            context: format!("resource_hierarchy for '{}'", hierarchy.child),
                        });
                    }

                    // Build graph for cycle detection
                    graph
                        .entry(hierarchy.child.clone())
                        .or_insert_with(Vec::new)
                        .push(parent.parent_type.clone());
                }
            }

            // Check for circular dependencies
            if let Err(mut cycle_errors) = self.detect_cycles(&graph) {
                errors.append(&mut cycle_errors);
            }
        }

        if errors.is_empty() {
            Ok(())
        } else {
            Err(errors)
        }
    }

    fn detect_cycles(&self, graph: &HashMap<String, Vec<String>>) -> Result<(), Vec<ValidationError>> {
        let mut errors = Vec::new();
        let mut visited = HashSet::new();
        let mut rec_stack = HashSet::new();

        for node in graph.keys() {
            if !visited.contains(node) {
                if let Some(cycle) = self.dfs_detect_cycle(node, graph, &mut visited, &mut rec_stack, &mut Vec::new()) {
                    errors.push(ValidationError::CircularHierarchy { path: cycle });
                }
            }
        }

        if errors.is_empty() {
            Ok(())
        } else {
            Err(errors)
        }
    }

    fn dfs_detect_cycle(
        &self,
        node: &str,
        graph: &HashMap<String, Vec<String>>,
        visited: &mut HashSet<String>,
        rec_stack: &mut HashSet<String>,
        path: &mut Vec<String>,
    ) -> Option<Vec<String>> {
        visited.insert(node.to_string());
        rec_stack.insert(node.to_string());
        path.push(node.to_string());

        if let Some(neighbors) = graph.get(node) {
            for neighbor in neighbors {
                if !visited.contains(neighbor) {
                    if let Some(cycle) = self.dfs_detect_cycle(neighbor, graph, visited, rec_stack, path) {
                        return Some(cycle);
                    }
                } else if rec_stack.contains(neighbor) {
                    // Found a cycle
                    let cycle_start = path.iter().position(|n| n == neighbor).unwrap();
                    let mut cycle = path[cycle_start..].to_vec();
                    cycle.push(neighbor.to_string());
                    return Some(cycle);
                }
            }
        }

        rec_stack.remove(node);
        path.pop();
        None
    }
}

// Convenience function
pub fn validate_schema(schema: &Schema) -> Result<(), Vec<ValidationError>> {
    SchemaValidator::new(schema).validate()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_valid_schema_passes() {
        let yaml = r#"
version: "1.0"
chunk_size: 100000
entity_types:
  - name: "user"
    category: "principal"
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
        let schema = Schema::from_yaml(yaml).unwrap();
        let result = validate_schema(&schema);
        assert!(result.is_ok());
    }

    #[test]
    fn test_unknown_entity_type_in_relationship() {
        let yaml = r#"
version: "1.0"
chunk_size: 100000
entity_types:
  - name: "user"
    category: "principal"
relationships:
  - name: "access"
    subject_types: ["user"]
    resource_types: ["unknown_type"]
    storage_strategy: "bitmap"
"#;
        let schema = Schema::from_yaml(yaml).unwrap();
        let result = validate_schema(&schema);

        assert!(result.is_err());
        let errors = result.unwrap_err();
        assert_eq!(errors.len(), 1);

        match &errors[0] {
            ValidationError::UnknownEntityType { entity_type, context } => {
                assert_eq!(entity_type, "unknown_type");
                assert!(context.contains("access"));
            }
            _ => panic!("Expected UnknownEntityType error"),
        }
    }

    #[test]
    fn test_duplicate_entity_names() {
        let yaml = r#"
version: "1.0"
chunk_size: 100000
entity_types:
  - name: "user"
    category: "principal"
  - name: "user"
    category: "resource"
relationships: []
"#;
        let schema = Schema::from_yaml(yaml).unwrap();
        let result = validate_schema(&schema);

        assert!(result.is_err());
        let errors = result.unwrap_err();
        assert_eq!(errors.len(), 1);

        match &errors[0] {
            ValidationError::DuplicateEntityName { name } => {
                assert_eq!(name, "user");
            }
            _ => panic!("Expected DuplicateEntityName error"),
        }
    }

    #[test]
    fn test_circular_hierarchy_detection() {
        let yaml = r#"
version: "1.0"
chunk_size: 100000
entity_types:
  - name: "folder"
    category: "resource"
  - name: "subfolder"
    category: "resource"
relationships:
  - name: "contains"
    subject_types: ["folder"]
    resource_types: ["subfolder"]
    storage_strategy: "bitmap"
resource_hierarchy:
  - child: "folder"
    parents:
      - type: "subfolder"
        via_relationship: "contains"
  - child: "subfolder"
    parents:
      - type: "folder"
        via_relationship: "contains"
"#;
        let schema = Schema::from_yaml(yaml).unwrap();
        let result = validate_schema(&schema);

        assert!(result.is_err());
        let errors = result.unwrap_err();

        // Should find a circular hierarchy
        let has_cycle = errors.iter().any(|e| matches!(e, ValidationError::CircularHierarchy { .. }));
        assert!(has_cycle, "Expected CircularHierarchy error");
    }

    #[test]
    fn test_invalid_relationship_config_set_with_aggregates() {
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
    uses_aggregates: true
"#;
        let schema = Schema::from_yaml(yaml).unwrap();
        let result = validate_schema(&schema);

        assert!(result.is_err());
        let errors = result.unwrap_err();

        let has_invalid_config = errors.iter().any(|e| {
            matches!(e, ValidationError::InvalidRelationshipConfig { relationship_name, reason }
                if relationship_name == "membership" && reason.contains("SET storage"))
        });
        assert!(has_invalid_config, "Expected InvalidRelationshipConfig error for SET with aggregates");
    }

    #[test]
    fn test_aggregates_require_bidirectional() {
        let yaml = r#"
version: "1.0"
chunk_size: 100000
entity_types:
  - name: "user"
    category: "principal"
  - name: "document"
    category: "resource"
relationships:
  - name: "access"
    subject_types: ["user"]
    resource_types: ["document"]
    storage_strategy: "bitmap"
    bidirectional: false
    uses_aggregates: true
"#;
        let schema = Schema::from_yaml(yaml).unwrap();
        let result = validate_schema(&schema);

        assert!(result.is_err());
        let errors = result.unwrap_err();

        let has_invalid_config = errors.iter().any(|e| {
            matches!(e, ValidationError::InvalidRelationshipConfig { relationship_name, reason }
                if relationship_name == "access" && reason.contains("bidirectional"))
        });
        assert!(has_invalid_config, "Expected InvalidRelationshipConfig error for aggregates without bidirectional");
    }

    #[test]
    fn test_unknown_relationship_in_expansion() {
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
principal_expansion:
  - from: "user"
    to: "group"
    via_relationship: "unknown_relationship"
"#;
        let schema = Schema::from_yaml(yaml).unwrap();
        let result = validate_schema(&schema);

        assert!(result.is_err());
        let errors = result.unwrap_err();

        let has_unknown_rel = errors.iter().any(|e| {
            matches!(e, ValidationError::UnknownRelationship { relationship_name, .. }
                if relationship_name == "unknown_relationship")
        });
        assert!(has_unknown_rel, "Expected UnknownRelationship error");
    }

    #[test]
    fn test_unknown_entity_in_hierarchy() {
        let yaml = r#"
version: "1.0"
chunk_size: 100000
entity_types:
  - name: "document"
    category: "resource"
relationships:
  - name: "contains"
    subject_types: ["document"]
    resource_types: ["document"]
    storage_strategy: "bitmap"
resource_hierarchy:
  - child: "document"
    parents:
      - type: "unknown_folder"
        via_relationship: "contains"
"#;
        let schema = Schema::from_yaml(yaml).unwrap();
        let result = validate_schema(&schema);

        assert!(result.is_err());
        let errors = result.unwrap_err();

        let has_unknown_entity = errors.iter().any(|e| {
            matches!(e, ValidationError::UnknownEntityType { entity_type, .. }
                if entity_type == "unknown_folder")
        });
        assert!(has_unknown_entity, "Expected UnknownEntityType error");
    }

    #[test]
    fn test_multiple_errors_reported() {
        let yaml = r#"
version: "1.0"
chunk_size: 100000
entity_types:
  - name: "user"
    category: "principal"
relationships:
  - name: "access"
    subject_types: ["user"]
    resource_types: ["unknown_type"]
    storage_strategy: "set"
    uses_aggregates: true
"#;
        let schema = Schema::from_yaml(yaml).unwrap();
        let result = validate_schema(&schema);

        assert!(result.is_err());
        let errors = result.unwrap_err();

        // Should have multiple errors:
        // 1. Unknown entity type
        // 2. SET with aggregates
        assert!(errors.len() >= 2, "Expected at least 2 errors, got {}", errors.len());
    }
}
