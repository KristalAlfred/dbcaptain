use std::path::PathBuf;

use anyhow::{Context, Result};

use crate::cli::OutputFormat;
use crate::format;
use crate::interpret::interpret_record;
use crate::schema_registry::SchemaRegistry;

pub fn run(
    file: PathBuf,
    schema_name: String,
    id: Option<u32>,
    search: Option<String>,
    output_format: OutputFormat,
) -> Result<()> {
    let registry = SchemaRegistry::new();
    let schema = registry.get(&schema_name)?;

    let data = std::fs::read(&file).with_context(|| format!("reading {}", file.display()))?;
    let dbc =
        dbc_core::DbcFile::read(&data).with_context(|| format!("parsing {}", file.display()))?;

    schema
        .to_core_schema()
        .validate_against(dbc.header())
        .context("schema does not match DBC header")?;

    let search_lower = search.as_ref().map(|s| s.to_lowercase());

    let records: Vec<_> = dbc
        .records()
        .iter()
        .filter(|r| id.is_none() || id == Some(r.id()))
        .map(|r| interpret_record(r, &dbc, &schema))
        .collect::<Result<Vec<_>>>()?
        .into_iter()
        .filter(|r| {
            if let Some(query) = &search_lower {
                r.fields.iter().any(|(_, val)| {
                    if let crate::interpret::FieldValue::String(s) = val {
                        s.to_lowercase().contains(query)
                    } else {
                        false
                    }
                })
            } else {
                true
            }
        })
        .collect();

    if records.is_empty() && let Some(id) = id {
        anyhow::bail!("no record with ID {id}");
    }

    let single = id.is_some();
    let wide = schema.fields.len() > 20;
    let output = format::format_records(&records, &output_format, single && wide)?;
    print!("{output}");
    Ok(())
}
