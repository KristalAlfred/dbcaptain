use std::path::PathBuf;

use anyhow::{Context, Result};

use crate::schema_registry::SchemaRegistry;

pub fn run(file: PathBuf, schema_name: String) -> Result<()> {
    let registry = SchemaRegistry::new();
    let schema = registry.get(&schema_name)?;
    let core_schema = schema.to_core_schema();

    let data = std::fs::read(&file).with_context(|| format!("reading {}", file.display()))?;
    let dbc =
        dbc_core::DbcFile::read(&data).with_context(|| format!("parsing {}", file.display()))?;

    // Check field count match
    core_schema
        .validate_against(dbc.header())
        .context("schema does not match DBC header")?;

    // Check record size if schema specifies it
    if let Some(expected_size) = schema.table.record_size {
        let actual_size = dbc.header().record_size;
        if actual_size != expected_size {
            anyhow::bail!(
                "record size mismatch: schema expects {} bytes, DBC has {} bytes",
                expected_size,
                actual_size
            );
        }
    }

    // Check string ref validity
    let string_indices: Vec<usize> = core_schema.string_ref_indices().collect();
    let mut errors = Vec::new();
    for record in dbc.records() {
        for &idx in &string_indices {
            if let Some(offset) = record.get(idx)
                && offset != 0
                && let Err(e) = dbc.string(offset)
            {
                errors.push(format!("record {}, field {idx}: {e}", record.id()));
            }
        }
    }

    if !errors.is_empty() {
        for e in &errors {
            eprintln!("error: {e}");
        }
        anyhow::bail!("{} string reference error(s) found", errors.len());
    }

    println!(
        "valid: {} records, {} fields",
        dbc.record_count(),
        dbc.field_count()
    );
    Ok(())
}
