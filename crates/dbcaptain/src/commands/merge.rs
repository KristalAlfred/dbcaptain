use std::path::PathBuf;

use anyhow::{Context, Result};

use crate::schema_registry::SchemaRegistry;

pub fn run(
    base_path: PathBuf,
    patch_path: PathBuf,
    output: PathBuf,
    schema_name: String,
) -> Result<()> {
    let registry = SchemaRegistry::new();
    let schema = registry.get(&schema_name)?;
    let core_schema = schema.to_core_schema();

    let base_data =
        std::fs::read(&base_path).with_context(|| format!("reading {}", base_path.display()))?;
    let base = dbc_core::DbcFile::read(&base_data)
        .with_context(|| format!("parsing {}", base_path.display()))?;

    let patch_data =
        std::fs::read(&patch_path).with_context(|| format!("reading {}", patch_path.display()))?;
    let patch = dbc_core::DbcFile::read(&patch_data)
        .with_context(|| format!("parsing {}", patch_path.display()))?;

    let merged = base.merge(&patch, &core_schema).context("merge failed")?;

    let bytes = merged.write();
    std::fs::write(&output, bytes).with_context(|| format!("writing {}", output.display()))?;

    eprintln!(
        "merged {} records ({} base + {} patch) → {}",
        merged.record_count(),
        base.record_count(),
        patch.record_count(),
        output.display()
    );
    Ok(())
}
