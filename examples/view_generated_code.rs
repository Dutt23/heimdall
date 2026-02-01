// Example: View generated code from schema
// Run with: cargo run --example view_generated_code

use heimdall::schema::{generate_schema_code, Schema};

fn main() {
    let yaml = r#"
version: "1.0"
chunk_size: 100000
entity_types:
  - name: "user"
    category: "principal"
    uses_aggregates: true
  - name: "group"
    category: "principal"
    uses_aggregates: false
  - name: "grid"
    category: "resource"
    aliases: ["dashboard"]
  - name: "collection"
    category: "resource"
  - name: "workspace"
    category: "resource"
  - name: "portfolio"
    category: "resource"
relationships:
  - name: "membership"
    subject_types: ["user"]
    resource_types: ["group"]
    storage_strategy: "set"
    bidirectional: false
    uses_aggregates: false
  - name: "grants"
    subject_types: ["user", "group"]
    resource_types: ["grid", "collection"]
    storage_strategy: "bitmap"
    bidirectional: true
    uses_aggregates: true
"#;

    let schema = Schema::from_yaml(yaml).expect("Failed to parse schema");
    let generated_code = generate_schema_code(&schema);

    println!("=== GENERATED CODE ===\n");
    println!("{}", generated_code);
}
