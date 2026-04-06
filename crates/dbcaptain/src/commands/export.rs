use std::path::PathBuf;

use anyhow::{Context, Result};

use crate::cli::ExportFormat;
use crate::format;
use crate::interpret::interpret_record;
use crate::schema_registry::SchemaRegistry;

pub fn run(file: PathBuf, schema_name: String, export_format: ExportFormat) -> Result<()> {
    let registry = SchemaRegistry::new();
    let schema = registry.get(&schema_name)?;

    let data = std::fs::read(&file).with_context(|| format!("reading {}", file.display()))?;
    let dbc =
        dbc_core::DbcFile::read(&data).with_context(|| format!("parsing {}", file.display()))?;

    schema
        .to_core_schema()
        .validate_against(dbc.header())
        .context("schema does not match DBC header")?;

    let records: Vec<_> = dbc
        .records()
        .iter()
        .map(|r| interpret_record(r, &dbc, &schema))
        .collect::<Result<_>>()?;

    match export_format {
        ExportFormat::Json => {
            let output = format::format_json(&records)?;
            print!("{output}");
        }
        ExportFormat::Csv => {
            let mut writer = csv::Writer::from_writer(std::io::stdout());
            format::write_csv(&records, &mut writer)?;
            writer.flush()?;
        }
    }
    Ok(())
}
