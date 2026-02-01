// Build script - generates schema types at compile time
// Reads schema.yaml and generates Rust code to OUT_DIR
// NOTE: This file must be self-contained and cannot depend on the heimdall crate

use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::env;
use std::fs;
use std::path::{Path, PathBuf};

// Local struct for build-time reachability computation
#[derive(Debug, Clone, Copy)]
struct ReachabilityPaths {
    direct_grant: bool,
    via_expansion: bool,
    via_hierarchy: bool,
    via_both: bool,
}

fn main() {
    // Get the schema file path (default or from env)
    let schema_path = get_schema_path();

    // VALIDATION: Check if schema file exists
    if !schema_path.exists() {
        eprintln!("\n❌ ERROR: Schema file not found!");
        eprintln!("   Expected: {}", schema_path.display());
        eprintln!("\n📋 To fix this:");
        eprintln!("   1. Copy the example schema:");
        eprintln!("      cp schema.example.yaml schema.yaml");
        eprintln!("\n   2. Customize for your application:");
        eprintln!("      vim schema.yaml");
        eprintln!("\n   3. Rebuild:");
        eprintln!("      cargo build");
        eprintln!("\n   See SCHEMA.md for detailed documentation.\n");
        std::process::exit(1);
    }

    println!("cargo:rerun-if-changed={}", schema_path.display());

    // Read and generate schema
    match generate_schema_types(&schema_path) {
        Ok(()) => {
            eprintln!("✅ Schema types generated successfully from {}", schema_path.display());
        }
        Err(e) => {
            eprintln!("\n❌ Schema generation failed:");
            eprintln!("{}", e);
            eprintln!("\nPlease fix the schema and rebuild.\n");
            std::process::exit(1);
        }
    }
}

fn get_schema_path() -> PathBuf {
    // Check for SCHEMA_PATH env var first
    if let Ok(path) = env::var("SCHEMA_PATH") {
        return PathBuf::from(path);
    }

    // Default to schema.yaml in project root
    let manifest_dir = env::var("CARGO_MANIFEST_DIR").unwrap();
    PathBuf::from(manifest_dir).join("schema.yaml")
}

fn generate_schema_types(schema_path: &Path) -> Result<(), String> {
    // Check if schema file exists
    if !schema_path.exists() {
        return Err(format!(
            "Schema file not found: {}\n\nHint: Create a schema.yaml file or set SCHEMA_PATH environment variable.",
            schema_path.display()
        ));
    }

    // Read schema file
    let schema_yaml = fs::read_to_string(schema_path)
        .map_err(|e| format!("Failed to read schema file: {}", e))?;

    // Parse schema
    let schema = Schema::from_yaml(&schema_yaml)?;

    // Validate schema
    validate_schema(&schema)?;

    // Generate code
    let generated_code = generate_code(&schema);

    // Write to OUT_DIR
    write_generated_code(&generated_code)?;

    Ok(())
}

fn write_generated_code(code: &str) -> Result<(), String> {
    let out_dir = env::var("OUT_DIR")
        .map_err(|_| "OUT_DIR environment variable not set".to_string())?;

    let dest_path = Path::new(&out_dir).join("schema_types.rs");

    fs::write(&dest_path, code)
        .map_err(|e| format!("Failed to write generated code to {}: {}", dest_path.display(), e))?;

    eprintln!("📝 Generated code written to: {}", dest_path.display());

    Ok(())
}

// ============================================================================
// Schema Types (duplicated from src/schema/types.rs for build script)
// ============================================================================

#[derive(Debug, Clone, Serialize, Deserialize)]
struct Schema {
    version: String,
    chunk_size: u32,
    entity_types: Vec<EntityType>,
    relationships: Vec<Relationship>,
    principal_expansion: Option<Vec<PrincipalExpansion>>,
    resource_hierarchy: Option<Vec<ResourceHierarchy>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct EntityType {
    name: String,
    category: EntityCategory,
    #[serde(default)]
    uses_aggregates: bool,
    #[serde(default)]
    aliases: Vec<String>,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
enum EntityCategory {
    Principal,
    Resource,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct Relationship {
    name: String,
    subject_types: Vec<String>,
    resource_types: Vec<String>,
    storage_strategy: StorageStrategy,
    #[serde(default)]
    bidirectional: bool,
    #[serde(default)]
    uses_aggregates: bool,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
enum StorageStrategy {
    Set,
    Bitmap,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct PrincipalExpansion {
    from: String,
    to: String,
    via_relationship: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct ResourceHierarchy {
    child: String,
    parents: Vec<ParentRelation>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct ParentRelation {
    #[serde(rename = "type")]
    parent_type: String,
    via_relationship: String,
}

impl Schema {
    fn from_yaml(yaml: &str) -> Result<Self, String> {
        serde_yaml::from_str(yaml).map_err(|e| format!("Failed to parse schema: {}", e))
    }
}

// ============================================================================
// Validation (simplified version from src/schema/validator.rs)
// ============================================================================

fn validate_schema(schema: &Schema) -> Result<(), String> {
    let mut errors = Vec::new();

    // Collect entity names
    let mut entity_names = HashSet::new();
    for entity in &schema.entity_types {
        if !entity_names.insert(entity.name.clone()) {
            errors.push(format!("Duplicate entity name: '{}'", entity.name));
        }
    }

    // Collect relationship names
    let relationship_names: HashSet<_> = schema.relationships.iter().map(|r| r.name.clone()).collect();

    // Validate relationships
    for rel in &schema.relationships {
        for subject in &rel.subject_types {
            if !entity_names.contains(subject) {
                errors.push(format!("Unknown entity type '{}' in relationship '{}'", subject, rel.name));
            }
        }
        for resource in &rel.resource_types {
            if !entity_names.contains(resource) {
                errors.push(format!("Unknown entity type '{}' in relationship '{}'", resource, rel.name));
            }
        }

        // Validate relationship constraints
        if rel.storage_strategy == StorageStrategy::Set && rel.uses_aggregates {
            errors.push(format!("Relationship '{}': SET storage cannot use aggregates", rel.name));
        }
        if rel.uses_aggregates && !rel.bidirectional {
            errors.push(format!("Relationship '{}': aggregates require bidirectional relationships", rel.name));
        }
    }

    // Validate principal expansion
    if let Some(expansions) = &schema.principal_expansion {
        for exp in expansions {
            if !entity_names.contains(&exp.from) {
                errors.push(format!("Unknown entity '{}' in principal_expansion", exp.from));
            }
            if !entity_names.contains(&exp.to) {
                errors.push(format!("Unknown entity '{}' in principal_expansion", exp.to));
            }
            if !relationship_names.contains(&exp.via_relationship) {
                errors.push(format!("Unknown relationship '{}' in principal_expansion", exp.via_relationship));
            }
        }
    }

    // Validate resource hierarchy
    if let Some(hierarchies) = &schema.resource_hierarchy {
        for hier in hierarchies {
            if !entity_names.contains(&hier.child) {
                errors.push(format!("Unknown entity '{}' in resource_hierarchy", hier.child));
            }
            for parent in &hier.parents {
                if !entity_names.contains(&parent.parent_type) {
                    errors.push(format!("Unknown entity '{}' in resource_hierarchy", parent.parent_type));
                }
                if !relationship_names.contains(&parent.via_relationship) {
                    errors.push(format!("Unknown relationship '{}' in resource_hierarchy", parent.via_relationship));
                }
            }
        }
    }

    if !errors.is_empty() {
        let mut msg = String::from("Schema validation failed:\n\n");
        for (idx, error) in errors.iter().enumerate() {
            msg.push_str(&format!("  {}. {}\n", idx + 1, error));
        }
        return Err(msg);
    }

    Ok(())
}

// ============================================================================
// Code Generation (from src/schema/codegen.rs)
// ============================================================================

fn generate_code(schema: &Schema) -> String {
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

fn generate_principal_enum(schema: &Schema) -> String {
    let principals: Vec<_> = schema.entity_types.iter()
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
        if idx > 0 { code.push_str(", "); }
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
    let resources: Vec<_> = schema.entity_types.iter()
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
        if idx > 0 { code.push_str(", "); }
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
}"#.to_string()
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
    let principals: Vec<_> = schema.entity_types.iter()
        .filter(|e| e.category == EntityCategory::Principal)
        .collect();

    let resources: Vec<_> = schema.entity_types.iter()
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
            schema
        ));
    }

    // Generate Principal → Resource lookup (table-based)
    if !principal_to_resource.is_empty() {
        code.push_str(&generate_lookup_table_principal_to_resource(
            &principals,
            &resources,
            &principal_to_resource,
            schema
        ));
    }

    // Generate Resource → Resource lookup (table-based)
    if !resource_to_resource.is_empty() {
        code.push_str(&generate_lookup_table_resource_to_resource(
            &resources,
            &resource_to_resource,
            schema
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
    let rel_id_map: std::collections::HashMap<&str, usize> = schema.relationships.iter()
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
    code.push_str(&format!("const PRINCIPAL_TO_PRINCIPAL_TABLE: [[u8; {}]; {}] = [\n", num_principals, num_principals));
    for row in &table {
        code.push_str("    [");
        for (i, &val) in row.iter().enumerate() {
            if i > 0 { code.push_str(", "); }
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
    let rel_id_map: std::collections::HashMap<&str, usize> = schema.relationships.iter()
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
    code.push_str(&format!("const PRINCIPAL_TO_RESOURCE_TABLE: [[u8; {}]; {}] = [\n", num_resources, num_principals));
    for row in &table {
        code.push_str("    [");
        for (i, &val) in row.iter().enumerate() {
            if i > 0 { code.push_str(", "); }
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
    let rel_id_map: std::collections::HashMap<&str, usize> = schema.relationships.iter()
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
    code.push_str(&format!("const RESOURCE_TO_RESOURCE_TABLE: [[u8; {}]; {}] = [\n", num_resources, num_resources));
    for row in &table {
        code.push_str("    [");
        for (i, &val) in row.iter().enumerate() {
            if i > 0 { code.push_str(", "); }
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
    let principals: Vec<_> = schema.entity_types.iter()
        .filter(|e| e.category == EntityCategory::Principal)
        .collect();

    if principals.is_empty() {
        return String::new();
    }

    // Build expansion map from principal_expansion config
    let mut expansion_map: std::collections::HashMap<String, Vec<(String, String)>> = std::collections::HashMap::new();

    if let Some(expansions) = &schema.principal_expansion {
        for exp in expansions {
            expansion_map.entry(exp.from.clone())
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
    let resources: Vec<_> = schema.entity_types.iter()
        .filter(|e| e.category == EntityCategory::Resource)
        .collect();

    if resources.is_empty() {
        return String::new();
    }

    // Build parent map from resource_hierarchy config
    let mut parent_map: std::collections::HashMap<String, Vec<(String, String)>> = std::collections::HashMap::new();

    if let Some(hierarchies) = &schema.resource_hierarchy {
        for hierarchy in hierarchies {
            for parent in &hierarchy.parents {
                parent_map.entry(hierarchy.child.clone())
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
    let principals: Vec<_> = schema.entity_types.iter()
        .filter(|e| e.category == EntityCategory::Principal)
        .collect();

    let resources: Vec<_> = schema.entity_types.iter()
        .filter(|e| e.category == EntityCategory::Resource)
        .collect();

    let num_principals = principals.len();
    let num_resources = resources.len();

    // Compute reachability for each (principal, resource) pair
    code.push_str(&format!("/// Compile-time reachability table: [principals][resources]\n"));
    code.push_str(&format!("pub const REACHABILITY_TABLE: [[ReachabilityPaths; {}]; {}] = [\n", num_resources, num_principals));

    for principal in &principals {
        code.push_str("    [\n");

        for resource in &resources {
            let paths = compute_reachability_paths(schema, principal, resource);
            code.push_str(&format!("        ReachabilityPaths {{ \
                direct_grant: {}, via_expansion: {}, via_hierarchy: {}, via_both: {} }}, // {} → {}\n",
                paths.direct_grant, paths.via_expansion, paths.via_hierarchy, paths.via_both,
                principal.name, resource.name));
        }

        code.push_str("    ],\n");
    }

    code.push_str("];\n");

    code
}

fn compute_reachability_paths(schema: &Schema, principal: &EntityType, resource: &EntityType) -> ReachabilityPaths {
    // TODO: Add schema validation - ensure no cycles, valid relationships, etc.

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
    if !paths.via_both {  // Only check if not already found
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
        rel.subject_types.contains(&subject_type.to_string()) &&
        rel.resource_types.contains(&resource_type.to_string())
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
