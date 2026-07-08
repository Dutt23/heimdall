// Build script - generates schema types at compile time
// Reads schema.yaml and generates Rust code to OUT_DIR
// NOTE: This file must be self-contained and cannot depend on the heimdall crate.
// The actual parsing/validation/codegen logic lives in the heimdall-schema-gen
// crate (a build-dependency), shared with the heimdall lib crate.

use std::env;
use std::fs;
use std::path::{Path, PathBuf};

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
    let schema = heimdall_schema_gen::Schema::from_yaml(&schema_yaml)?;

    // Validate schema
    heimdall_schema_gen::validate_schema(&schema).map_err(|errs| format!("{:?}", errs))?;

    // Generate code
    let generated_code = heimdall_schema_gen::generate_code(&schema);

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
