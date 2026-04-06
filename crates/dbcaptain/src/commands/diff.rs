use std::collections::BTreeMap;
use std::path::PathBuf;

use anyhow::{Context, Result};

use crate::interpret::{interpret_record, InterpretedRecord};
use crate::schema_registry::SchemaRegistry;

pub fn run(a_path: PathBuf, b_path: PathBuf, schema_name: String) -> Result<()> {
    let registry = SchemaRegistry::new();
    let schema = registry.get(&schema_name)?;
    let core_schema = schema.to_core_schema();

    let a_data = std::fs::read(&a_path).with_context(|| format!("reading {}", a_path.display()))?;
    let a_dbc = dbc_core::DbcFile::read(&a_data)
        .with_context(|| format!("parsing {}", a_path.display()))?;
    core_schema
        .validate_against(a_dbc.header())
        .context("schema does not match first DBC")?;

    let b_data = std::fs::read(&b_path).with_context(|| format!("reading {}", b_path.display()))?;
    let b_dbc = dbc_core::DbcFile::read(&b_data)
        .with_context(|| format!("parsing {}", b_path.display()))?;
    core_schema
        .validate_against(b_dbc.header())
        .context("schema does not match second DBC")?;

    let a_map: BTreeMap<u32, InterpretedRecord> = a_dbc
        .records()
        .iter()
        .map(|r| interpret_record(r, &a_dbc, &schema).map(|ir| (ir.id, ir)))
        .collect::<Result<_>>()?;

    let b_map: BTreeMap<u32, InterpretedRecord> = b_dbc
        .records()
        .iter()
        .map(|r| interpret_record(r, &b_dbc, &schema).map(|ir| (ir.id, ir)))
        .collect::<Result<_>>()?;

    let mut has_diff = false;

    // Removed records (in A but not B)
    for id in a_map.keys() {
        if !b_map.contains_key(id) {
            println!("- removed ID {id}");
            has_diff = true;
        }
    }

    // Added records (in B but not A)
    for id in b_map.keys() {
        if !a_map.contains_key(id) {
            println!("+ added ID {id}");
            has_diff = true;
        }
    }

    // Changed records
    for (id, a_rec) in &a_map {
        if let Some(b_rec) = b_map.get(id) {
            let mut changed = false;
            for (a_field, b_field) in a_rec.fields.iter().zip(b_rec.fields.iter()) {
                if a_field.1.to_string() != b_field.1.to_string() {
                    if !changed {
                        println!("~ changed ID {id}:");
                        changed = true;
                        has_diff = true;
                    }
                    println!("  {}: {} → {}", a_field.0, a_field.1, b_field.1);
                }
            }
        }
    }

    if !has_diff {
        println!("no differences");
    }

    Ok(())
}
