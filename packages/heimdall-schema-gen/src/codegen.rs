// Code generation for schema types
// Generates Rust enums, lookup tables, and reachability tables from schema.
// This is the canonical generator used by both the auth-service build script
// (build.rs) and the library's unit tests / examples.

use crate::types::{EntityCategory, EntityType, Schema, StorageStrategy};
use std::collections::HashSet;

// Build-time reachability computation helper
#[derive(Debug, Clone, Copy)]
struct ReachabilityPaths {
    direct_grant: bool,
    via_expansion: bool,
    via_hierarchy: bool,
    via_both: bool,
}

/// Generate complete schema types module
pub fn generate_code(schema: &Schema) -> String {
    let mut code = String::new();

    // Header
    code.push_str("// AUTO-GENERATED CODE - DO NOT EDIT\n");
    code.push_str("// Generated from schema.yaml by build.rs\n\n");

    // Generate enums
    code.push_str(&generate_principal_enum(schema));
    code.push_str("\n\n");
    code.push_str(&generate_resource_enum(schema));
    code.push_str("\n\n");
    code.push_str(&generate_storage_strategy_enum());
    code.push_str("\n\n");
    code.push_str(&generate_relationship_enum(schema));
    code.push_str("\n\n");

    // Generate hierarchy methods
    code.push_str(&generate_principal_expansion(schema));
    code.push_str("\n\n");
    code.push_str(&generate_resource_hierarchy(schema));
    code.push_str("\n\n");

    // Generate lookup tables
    code.push_str(&generate_relationship_lookup(schema));
    code.push_str("\n\n");

    // Generate reachability table
    code.push_str(&generate_reachability_table(schema));

    code
}

/// Alias for generate_code (used by examples/tests expecting this name)
pub fn generate_schema_code(schema: &Schema) -> String {
    generate_code(schema)
}

fn generate_principal_enum(schema: &Schema) -> String {
    let principals: Vec<_> = schema
        .entity_types
        .iter()
        .filter(|e| e.category == EntityCategory::Principal)
        .collect();

    if principals.is_empty() {
        return String::new();
    }

    let mut code = String::new();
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
    code.push_str("    pub const NAMES: &'static [&'static str] = &[");
    for (idx, entity) in principals.iter().enumerate() {
        if idx > 0 {
            code.push_str(", ");
        }
        code.push_str(&format!("\"{}\"", entity.name));
    }
    code.push_str("];\n\n");

    code.push_str("    #[inline(always)]\n");
    code.push_str("    pub const fn as_str(self) -> &'static str {\n");
    code.push_str("        Self::NAMES[self as usize]\n");
    code.push_str("    }\n\n");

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

    // Generate all() method that returns all principal types
    code.push_str("    /// Returns all principal types defined in the schema\n");
    code.push_str("    #[inline(always)]\n");
    code.push_str("    pub const fn all() -> &'static [Self] {\n");
    code.push_str("        &[\n");
    for entity in &principals {
        let variant = to_pascal_case(&entity.name);
        code.push_str(&format!("            Self::{},\n", variant));
    }
    code.push_str("        ]\n");
    code.push_str("    }\n\n");

    code.push_str("    #[inline(always)]\n");
    code.push_str("    pub const fn uses_aggregates(self) -> bool {\n");
    code.push_str("        match self {\n");
    for entity in &principals {
        let variant = to_pascal_case(&entity.name);
        code.push_str(&format!("            Self::{} => {},\n", variant, entity.uses_aggregates));
    }
    code.push_str("        }\n");
    code.push_str("    }\n");
    code.push_str("}\n");

    code
}

fn generate_resource_enum(schema: &Schema) -> String {
    let resources: Vec<_> = schema
        .entity_types
        .iter()
        .filter(|e| e.category == EntityCategory::Resource)
        .collect();

    if resources.is_empty() {
        return String::new();
    }

    let mut code = String::new();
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
    code.push_str("    pub const NAMES: &'static [&'static str] = &[");
    for (idx, entity) in resources.iter().enumerate() {
        if idx > 0 {
            code.push_str(", ");
        }
        code.push_str(&format!("\"{}\"", entity.name));
    }
    code.push_str("];\n\n");

    code.push_str("    #[inline(always)]\n");
    code.push_str("    pub const fn as_str(self) -> &'static str {\n");
    code.push_str("        Self::NAMES[self as usize]\n");
    code.push_str("    }\n\n");

    code.push_str("    #[inline(always)]\n");
    code.push_str("    pub fn from_str(s: &str) -> Option<Self> {\n");
    code.push_str("        match s {\n");
    for entity in &resources {
        let variant = to_pascal_case(&entity.name);
        code.push_str(&format!("            \"{}\" => Some(Self::{}),\n", entity.name, variant));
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

fn generate_storage_strategy_enum() -> String {
    r#"/// Storage strategy for relationships
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum StorageStrategy {
    Set,
    Bitmap,
}"#
        .to_string()
}

fn generate_relationship_enum(schema: &Schema) -> String {
    if schema.relationships.is_empty() {
        return String::new();
    }

    let mut code = String::new();
    code.push_str("/// Relationship types\n");
    code.push_str("#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]\n");
    code.push_str("#[repr(u8)]\n");
    code.push_str("pub enum RelationshipType {\n");

    for (idx, rel) in schema.relationships.iter().enumerate() {
        let variant = to_pascal_case(&rel.name);
        code.push_str(&format!("    {} = {},\n", variant, idx));
    }
    code.push_str("}\n\n");

    code.push_str("impl RelationshipType {\n");

    // storage_strategy method
    code.push_str("    #[inline(always)]\n");
    code.push_str("    pub const fn storage_strategy(self) -> StorageStrategy {\n");
    code.push_str("        match self {\n");
    for rel in &schema.relationships {
        let variant = to_pascal_case(&rel.name);
        let strategy = match rel.storage_strategy {
            StorageStrategy::Set => "StorageStrategy::Set",
            StorageStrategy::Bitmap => "StorageStrategy::Bitmap",
        };
        code.push_str(&format!("            Self::{} => {},\n", variant, strategy));
    }
    code.push_str("        }\n");
    code.push_str("    }\n\n");

    // uses_aggregates method
    code.push_str("    #[inline(always)]\n");
    code.push_str("    pub const fn uses_aggregates(self) -> bool {\n");
    code.push_str("        match self {\n");
    for rel in &schema.relationships {
        let variant = to_pascal_case(&rel.name);
        code.push_str(&format!("            Self::{} => {},\n", variant, rel.uses_aggregates));
    }
    code.push_str("        }\n");
    code.push_str("    }\n\n");

    // is_bidirectional method
    code.push_str("    #[inline(always)]\n");
    code.push_str("    pub const fn is_bidirectional(self) -> bool {\n");
    code.push_str("        match self {\n");
    for rel in &schema.relationships {
        let variant = to_pascal_case(&rel.name);
        code.push_str(&format!("            Self::{} => {},\n", variant, rel.bidirectional));
    }
    code.push_str("        }\n");
    code.push_str("    }\n");
    code.push_str("}\n");

    code
}

fn generate_relationship_lookup(schema: &Schema) -> String {
    if schema.relationships.is_empty() {
        return String::new();
    }

    // Collect entity types
    let principals: Vec<_> = schema
        .entity_types
        .iter()
        .filter(|e| e.category == EntityCategory::Principal)
        .collect();

    let resources: Vec<_> = schema
        .entity_types
        .iter()
        .filter(|e| e.category == EntityCategory::Resource)
        .collect();

    let principal_names: HashSet<_> = principals.iter().map(|e| &e.name).collect();
    let resource_names: HashSet<_> = resources.iter().map(|e| &e.name).collect();

    let mut code = String::new();

    // Add constants
    code.push_str("const INVALID_RELATIONSHIP: u8 = 255;\n\n");

    // Categorize relationships
    let mut principal_to_principal = Vec::new();
    let mut principal_to_resource = Vec::new();
    let mut resource_to_resource = Vec::new();

    for rel in &schema.relationships {
        for subject in &rel.subject_types {
            for object in &rel.resource_types {
                let subject_is_principal = principal_names.contains(&subject);
                let object_is_principal = principal_names.contains(&object);
                let subject_is_resource = resource_names.contains(&subject);
                let object_is_resource = resource_names.contains(&object);

                if subject_is_principal && object_is_principal {
                    principal_to_principal.push((subject, object, &rel.name));
                } else if subject_is_principal && object_is_resource {
                    principal_to_resource.push((subject, object, &rel.name));
                } else if subject_is_resource && object_is_resource {
                    resource_to_resource.push((subject, object, &rel.name));
                }
            }
        }
    }

    // Generate Principal → Principal lookup (table-based)
    if !principal_to_principal.is_empty() {
        code.push_str(&generate_lookup_table_principal_to_principal(
            &principals,
            &principal_to_principal,
            schema,
        ));
    }

    // Generate Principal → Resource lookup (table-based)
    if !principal_to_resource.is_empty() {
        code.push_str(&generate_lookup_table_principal_to_resource(
            &principals,
            &resources,
            &principal_to_resource,
            schema,
        ));
    }

    // Generate Resource → Resource lookup (table-based)
    if !resource_to_resource.is_empty() {
        code.push_str(&generate_lookup_table_resource_to_resource(
            &resources,
            &resource_to_resource,
            schema,
        ));
    }

    code
}

// Helper: Generate lookup table for Principal → Principal relationships
fn generate_lookup_table_principal_to_principal(
    principals: &[&EntityType],
    relationships: &[(&String, &String, &String)],
    schema: &Schema,
) -> String {
    let num_principals = principals.len();
    let mut code = String::new();

    // Build relationship ID map
    let rel_id_map: std::collections::HashMap<&str, usize> = schema
        .relationships
        .iter()
        .enumerate()
        .map(|(i, r)| (r.name.as_str(), i))
        .collect();

    // Create lookup table
    let mut table = vec![vec![255u8; num_principals]; num_principals];

    for (subject, object, rel_name) in relationships {
        let subject_idx = principals.iter().position(|p| &p.name == *subject).unwrap();
        let object_idx = principals.iter().position(|p| &p.name == *object).unwrap();
        let rel_id = rel_id_map[rel_name.as_str()] as u8;
        table[subject_idx][object_idx] = rel_id;
    }

    // Generate const table
    code.push_str("/// Lookup table for Principal → Principal relationships\n");
    code.push_str(&format!(
        "const PRINCIPAL_TO_PRINCIPAL_TABLE: [[u8; {}]; {}] = [\n",
        num_principals, num_principals
    ));
    for row in &table {
        code.push_str("    [");
        for (i, &val) in row.iter().enumerate() {
            if i > 0 {
                code.push_str(", ");
            }
            code.push_str(&val.to_string());
        }
        code.push_str("],\n");
    }
    code.push_str("];\n\n");

    // Generate lookup function
    code.push_str("/// Lookup relationship type for Principal → Principal relationships\n");
    code.push_str("#[inline(always)]\n");
    code.push_str("pub const fn lookup_principal_to_principal(\n");
    code.push_str("    subject: PrincipalType,\n");
    code.push_str("    object: PrincipalType,\n");
    code.push_str(") -> Option<RelationshipType> {\n");
    code.push_str("    let rel_id = PRINCIPAL_TO_PRINCIPAL_TABLE[subject as usize][object as usize];\n");
    code.push_str("    if rel_id == INVALID_RELATIONSHIP {\n");
    code.push_str("        None\n");
    code.push_str("    } else {\n");
    code.push_str("        // SAFETY: Table contains only valid RelationshipType IDs or INVALID_RELATIONSHIP\n");
    code.push_str("        Some(unsafe { core::mem::transmute(rel_id) })\n");
    code.push_str("    }\n");
    code.push_str("}\n\n");

    code
}

// Helper: Generate lookup table for Principal → Resource relationships
fn generate_lookup_table_principal_to_resource(
    principals: &[&EntityType],
    resources: &[&EntityType],
    relationships: &[(&String, &String, &String)],
    schema: &Schema,
) -> String {
    let num_principals = principals.len();
    let num_resources = resources.len();
    let mut code = String::new();

    // Build relationship ID map
    let rel_id_map: std::collections::HashMap<&str, usize> = schema
        .relationships
        .iter()
        .enumerate()
        .map(|(i, r)| (r.name.as_str(), i))
        .collect();

    // Create lookup table
    let mut table = vec![vec![255u8; num_resources]; num_principals];

    for (subject, object, rel_name) in relationships {
        let subject_idx = principals.iter().position(|p| &p.name == *subject).unwrap();
        let object_idx = resources.iter().position(|r| &r.name == *object).unwrap();
        let rel_id = rel_id_map[rel_name.as_str()] as u8;
        table[subject_idx][object_idx] = rel_id;
    }

    // Generate const table
    code.push_str("/// Lookup table for Principal → Resource relationships\n");
    code.push_str(&format!(
        "const PRINCIPAL_TO_RESOURCE_TABLE: [[u8; {}]; {}] = [\n",
        num_resources, num_principals
    ));
    for row in &table {
        code.push_str("    [");
        for (i, &val) in row.iter().enumerate() {
            if i > 0 {
                code.push_str(", ");
            }
            code.push_str(&val.to_string());
        }
        code.push_str("],\n");
    }
    code.push_str("];\n\n");

    // Generate lookup function
    code.push_str("/// Lookup relationship type for Principal → Resource relationships\n");
    code.push_str("#[inline(always)]\n");
    code.push_str("pub const fn lookup_principal_to_resource(\n");
    code.push_str("    principal: PrincipalType,\n");
    code.push_str("    resource: ResourceType,\n");
    code.push_str(") -> Option<RelationshipType> {\n");
    code.push_str("    let rel_id = PRINCIPAL_TO_RESOURCE_TABLE[principal as usize][resource as usize];\n");
    code.push_str("    if rel_id == INVALID_RELATIONSHIP {\n");
    code.push_str("        None\n");
    code.push_str("    } else {\n");
    code.push_str("        // SAFETY: Table contains only valid RelationshipType IDs or INVALID_RELATIONSHIP\n");
    code.push_str("        Some(unsafe { core::mem::transmute(rel_id) })\n");
    code.push_str("    }\n");
    code.push_str("}\n\n");

    code
}

// Helper: Generate lookup table for Resource → Resource relationships
fn generate_lookup_table_resource_to_resource(
    resources: &[&EntityType],
    relationships: &[(&String, &String, &String)],
    schema: &Schema,
) -> String {
    let num_resources = resources.len();
    let mut code = String::new();

    // Build relationship ID map
    let rel_id_map: std::collections::HashMap<&str, usize> = schema
        .relationships
        .iter()
        .enumerate()
        .map(|(i, r)| (r.name.as_str(), i))
        .collect();

    // Create lookup table
    let mut table = vec![vec![255u8; num_resources]; num_resources];

    for (subject, object, rel_name) in relationships {
        let subject_idx = resources.iter().position(|r| &r.name == *subject).unwrap();
        let object_idx = resources.iter().position(|r| &r.name == *object).unwrap();
        let rel_id = rel_id_map[rel_name.as_str()] as u8;
        table[subject_idx][object_idx] = rel_id;
    }

    // Generate const table
    code.push_str("/// Lookup table for Resource → Resource relationships\n");
    code.push_str(&format!(
        "const RESOURCE_TO_RESOURCE_TABLE: [[u8; {}]; {}] = [\n",
        num_resources, num_resources
    ));
    for row in &table {
        code.push_str("    [");
        for (i, &val) in row.iter().enumerate() {
            if i > 0 {
                code.push_str(", ");
            }
            code.push_str(&val.to_string());
        }
        code.push_str("],\n");
    }
    code.push_str("];\n\n");

    // Generate lookup function
    code.push_str("/// Lookup relationship type for Resource → Resource relationships\n");
    code.push_str("#[inline(always)]\n");
    code.push_str("pub const fn lookup_resource_to_resource(\n");
    code.push_str("    subject: ResourceType,\n");
    code.push_str("    object: ResourceType,\n");
    code.push_str(") -> Option<RelationshipType> {\n");
    code.push_str("    let rel_id = RESOURCE_TO_RESOURCE_TABLE[subject as usize][object as usize];\n");
    code.push_str("    if rel_id == INVALID_RELATIONSHIP {\n");
    code.push_str("        None\n");
    code.push_str("    } else {\n");
    code.push_str("        // SAFETY: Table contains only valid RelationshipType IDs or INVALID_RELATIONSHIP\n");
    code.push_str("        Some(unsafe { core::mem::transmute(rel_id) })\n");
    code.push_str("    }\n");
    code.push_str("}\n\n");

    code
}

fn generate_principal_expansion(schema: &Schema) -> String {
    let mut code = String::new();

    // Get principals
    let principals: Vec<_> = schema
        .entity_types
        .iter()
        .filter(|e| e.category == EntityCategory::Principal)
        .collect();

    if principals.is_empty() {
        return String::new();
    }

    // Build expansion map from principal_expansion config
    let mut expansion_map: std::collections::HashMap<String, Vec<(String, String)>> =
        std::collections::HashMap::new();

    if let Some(expansions) = &schema.principal_expansion {
        for exp in expansions {
            expansion_map
                .entry(exp.from.clone())
                .or_insert_with(Vec::new)
                .push((exp.to.clone(), exp.via_relationship.clone()));
        }
    }

    code.push_str("/// Principal expansion configuration\n");
    code.push_str("impl PrincipalType {\n");
    code.push_str("    /// Returns the types this principal expands to, along with the relationship used\n");
    code.push_str("    pub const fn expand_to(self) -> &'static [(PrincipalType, RelationshipType)] {\n");
    code.push_str("        match self {\n");

    for entity in &principals {
        let variant = to_pascal_case(&entity.name);

        if let Some(expansions) = expansion_map.get(&entity.name) {
            code.push_str(&format!("            Self::{} => &[\n", variant));
            for (target, relationship) in expansions {
                let target_variant = to_pascal_case(target);
                let rel_variant = to_pascal_case(relationship);
                code.push_str(&format!(
                    "                (PrincipalType::{}, RelationshipType::{}),\n",
                    target_variant, rel_variant
                ));
            }
            code.push_str("            ],\n");
        } else {
            code.push_str(&format!("            Self::{} => &[],\n", variant));
        }
    }

    code.push_str("        }\n");
    code.push_str("    }\n");
    code.push_str("}\n");

    code
}

fn generate_resource_hierarchy(schema: &Schema) -> String {
    let mut code = String::new();

    // Get resources
    let resources: Vec<_> = schema
        .entity_types
        .iter()
        .filter(|e| e.category == EntityCategory::Resource)
        .collect();

    if resources.is_empty() {
        return String::new();
    }

    // Build parent map from resource_hierarchy config
    let mut parent_map: std::collections::HashMap<String, Vec<(String, String)>> =
        std::collections::HashMap::new();

    if let Some(hierarchies) = &schema.resource_hierarchy {
        for hierarchy in hierarchies {
            for parent in &hierarchy.parents {
                parent_map
                    .entry(hierarchy.child.clone())
                    .or_insert_with(Vec::new)
                    .push((parent.parent_type.clone(), parent.via_relationship.clone()));
            }
        }
    }

    code.push_str("/// Resource hierarchy configuration\n");
    code.push_str("impl ResourceType {\n");
    code.push_str("    /// Returns the parent types of this resource, along with the relationship used\n");
    code.push_str("    pub const fn parent_types(self) -> &'static [(ResourceType, RelationshipType)] {\n");
    code.push_str("        match self {\n");

    for entity in &resources {
        let variant = to_pascal_case(&entity.name);

        if let Some(parents) = parent_map.get(&entity.name) {
            code.push_str(&format!("            Self::{} => &[\n", variant));
            for (parent_type, relationship) in parents {
                let parent_variant = to_pascal_case(parent_type);
                let rel_variant = to_pascal_case(relationship);
                code.push_str(&format!(
                    "                (ResourceType::{}, RelationshipType::{}),\n",
                    parent_variant, rel_variant
                ));
            }
            code.push_str("            ],\n");
        } else {
            // Leaf node - no parents
            code.push_str(&format!("            Self::{} => &[],\n", variant));
        }
    }

    code.push_str("        }\n");
    code.push_str("    }\n");
    code.push_str("}\n");

    code
}

fn generate_reachability_table(schema: &Schema) -> String {
    let mut code = String::new();

    code.push_str("/// Reachability information for path pruning\n");
    code.push_str("#[derive(Copy, Clone, Debug)]\n");
    code.push_str("pub struct ReachabilityPaths {\n");
    code.push_str("    pub direct_grant: bool,           // P → R (direct grant exists)\n");
    code.push_str("    pub via_expansion: bool,          // P → P' → R (expand principal first)\n");
    code.push_str("    pub via_hierarchy: bool,          // P → R' → R (check parent resources)\n");
    code.push_str("    pub via_both: bool,               // P → P' → R' → R (both expansions)\n");
    code.push_str("}\n\n");

    code.push_str("impl ReachabilityPaths {\n");
    code.push_str("    pub const fn any_path_exists(self) -> bool {\n");
    code.push_str("        self.direct_grant || self.via_expansion || self.via_hierarchy || self.via_both\n");
    code.push_str("    }\n");
    code.push_str("}\n\n");

    // Get principal and resource types
    let principals: Vec<_> = schema
        .entity_types
        .iter()
        .filter(|e| e.category == EntityCategory::Principal)
        .collect();

    let resources: Vec<_> = schema
        .entity_types
        .iter()
        .filter(|e| e.category == EntityCategory::Resource)
        .collect();

    let num_principals = principals.len();
    let num_resources = resources.len();

    // Compute reachability for each (principal, resource) pair
    code.push_str("/// Compile-time reachability table: [principals][resources]\n");
    code.push_str(&format!(
        "pub const REACHABILITY_TABLE: [[ReachabilityPaths; {}]; {}] = [\n",
        num_resources, num_principals
    ));

    for principal in &principals {
        code.push_str("    [\n");

        for resource in &resources {
            let paths = compute_reachability_paths(schema, principal, resource);
            code.push_str(&format!(
                "        ReachabilityPaths {{ \
                direct_grant: {}, via_expansion: {}, via_hierarchy: {}, via_both: {} }}, // {} → {}\n",
                paths.direct_grant,
                paths.via_expansion,
                paths.via_hierarchy,
                paths.via_both,
                principal.name,
                resource.name
            ));
        }

        code.push_str("    ],\n");
    }

    code.push_str("];\n");

    code
}

fn compute_reachability_paths(schema: &Schema, principal: &EntityType, resource: &EntityType) -> ReachabilityPaths {
    let mut paths = ReachabilityPaths {
        direct_grant: false,
        via_expansion: false,
        via_hierarchy: false,
        via_both: false,
    };

    // Check direct: Can principal grant to resource directly?
    paths.direct_grant = can_grant_to(schema, &principal.name, &resource.name);

    // Check via expansion: P → P' → R
    // Get all types this principal can expand to
    let expansion_types = get_principal_expansions(schema, &principal.name);
    for expanded_type in &expansion_types {
        if can_grant_to(schema, expanded_type, &resource.name) {
            paths.via_expansion = true;
            break;
        }
    }

    // Check via hierarchy: P → R' → R
    // Get all ancestors of this resource
    let ancestors = get_resource_ancestors(schema, &resource.name);
    for ancestor in &ancestors {
        if can_grant_to(schema, &principal.name, ancestor) {
            paths.via_hierarchy = true;
            break;
        }
    }

    // Check via both: P → P' → R' → R
    if !paths.via_both {
        // Only check if not already found
        for expanded_type in &expansion_types {
            for ancestor in &ancestors {
                if can_grant_to(schema, expanded_type, ancestor) {
                    paths.via_both = true;
                    break;
                }
            }
            if paths.via_both {
                break;
            }
        }
    }

    paths
}

fn can_grant_to(schema: &Schema, subject_type: &str, resource_type: &str) -> bool {
    schema.relationships.iter().any(|rel| {
        rel.subject_types.contains(&subject_type.to_string())
            && rel.resource_types.contains(&resource_type.to_string())
    })
}

fn get_principal_expansions(schema: &Schema, principal_type: &str) -> Vec<String> {
    let mut expansions = vec![];

    if let Some(expansion_rules) = &schema.principal_expansion {
        for rule in expansion_rules {
            if rule.from == principal_type {
                expansions.push(rule.to.clone());
                // Recursively get expansions of expansions
                let nested = get_principal_expansions(schema, &rule.to);
                expansions.extend(nested);
            }
        }
    }

    expansions
}

fn get_resource_ancestors(schema: &Schema, resource_type: &str) -> Vec<String> {
    let mut ancestors = vec![];

    if let Some(hierarchies) = &schema.resource_hierarchy {
        for hierarchy in hierarchies {
            if hierarchy.child == resource_type {
                for parent in &hierarchy.parents {
                    ancestors.push(parent.parent_type.clone());
                    // Recursively get ancestors of ancestors
                    let nested = get_resource_ancestors(schema, &parent.parent_type);
                    ancestors.extend(nested);
                }
            }
        }
    }

    ancestors
}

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
    use crate::types::{EntityType, EntityCategory};

    fn create_test_schema() -> Schema {
        use crate::types::{Relationship, StorageStrategy};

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
        let code = generate_code(&schema);

        // Check header
        assert!(code.contains("AUTO-GENERATED CODE"));

        // Check both enums are present
        assert!(code.contains("pub enum PrincipalType"));
        assert!(code.contains("pub enum ResourceType"));
        assert!(code.contains("pub enum StorageStrategy"));

        // Verify it's valid Rust-ish (basic check)
        assert!(code.contains("impl PrincipalType"));
        assert!(code.contains("impl ResourceType"));

        // Reachability/expansion/hierarchy are now included (previously missing
        // from the stale lib-side generator)
        assert!(code.contains("REACHABILITY_TABLE"));
        assert!(code.contains("expand_to"));
        assert!(code.contains("parent_types"));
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

        // Table-based lookup: check the lookup functions and tables exist
        assert!(code.contains("pub const fn lookup_principal_to_principal"));
        assert!(code.contains("pub const fn lookup_principal_to_resource"));
        assert!(code.contains("PRINCIPAL_TO_PRINCIPAL_TABLE"));
        assert!(code.contains("PRINCIPAL_TO_RESOURCE_TABLE"));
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
        let code = generate_code(&schema);

        // Check all components are present
        assert!(code.contains("pub enum PrincipalType"));
        assert!(code.contains("pub enum ResourceType"));
        assert!(code.contains("pub enum StorageStrategy"));
        assert!(code.contains("pub enum RelationshipType"));
    }

    #[test]
    fn test_generate_reachability_table() {
        let schema = create_test_schema();
        let code = generate_reachability_table(&schema);

        assert!(code.contains("pub struct ReachabilityPaths"));
        assert!(code.contains("pub const REACHABILITY_TABLE"));
        assert!(code.contains("any_path_exists"));
    }

    #[test]
    fn test_generate_principal_expansion() {
        let mut schema = create_test_schema();
        schema.principal_expansion = Some(vec![crate::types::PrincipalExpansion {
            from: "user".to_string(),
            to: "group".to_string(),
            via_relationship: "membership".to_string(),
        }]);

        let code = generate_principal_expansion(&schema);
        assert!(code.contains("pub const fn expand_to"));
        assert!(code.contains("Self::User => &["));
        assert!(code.contains("(PrincipalType::Group, RelationshipType::Membership)"));
        assert!(code.contains("Self::Group => &[],"));
    }

    #[test]
    fn test_generate_resource_hierarchy() {
        let mut schema = create_test_schema();
        schema.resource_hierarchy = Some(vec![crate::types::ResourceHierarchy {
            child: "document".to_string(),
            parents: vec![crate::types::ParentRelation {
                parent_type: "folder".to_string(),
                via_relationship: "access".to_string(),
            }],
        }]);

        let code = generate_resource_hierarchy(&schema);
        assert!(code.contains("pub const fn parent_types"));
        assert!(code.contains("Self::Document => &["));
        assert!(code.contains("(ResourceType::Folder, RelationshipType::Access)"));
        assert!(code.contains("Self::Folder => &[],"));
    }
}
