use std::collections::BTreeMap;
use std::path::PathBuf;

use anyhow::{bail, Context, Result};

use crate::commands::create;
use crate::schema_registry::SchemaRegistry;

type BundleSection = Vec<(String, Vec<BTreeMap<String, toml::Value>>)>;

pub fn run(input: PathBuf, base_dir: PathBuf, output_dir: PathBuf) -> Result<()> {
    let raw =
        std::fs::read_to_string(&input).with_context(|| format!("reading {}", input.display()))?;
    let sections = parse_bundle(&raw)?;

    let registry = SchemaRegistry::new();

    // Validate all schema names upfront before any I/O
    let resolved: Vec<_> = sections
        .iter()
        .map(|(name, entries)| {
            let schema = registry
                .get(name)
                .with_context(|| format!("table '{name}' does not match any known schema"))?;
            Ok((name.as_str(), entries, schema))
        })
        .collect::<Result<Vec<_>>>()?;

    std::fs::create_dir_all(&output_dir)
        .with_context(|| format!("creating {}", output_dir.display()))?;

    for (name, entries, schema) in &resolved {
        let patch = create::build_dbc(entries, schema)
            .with_context(|| format!("building DBC for {name}"))?;

        let base_path = base_dir.join(format!("{name}.dbc"));
        let result = if base_path.exists() {
            let base_data = std::fs::read(&base_path)
                .with_context(|| format!("reading {}", base_path.display()))?;
            let base = dbc_core::DbcFile::read(&base_data)
                .with_context(|| format!("parsing {}", base_path.display()))?;
            let core_schema = schema.to_core_schema();
            base.merge(&patch, &core_schema)
                .with_context(|| format!("merging {name}"))?
        } else {
            patch
        };

        let out_path = output_dir.join(format!("{name}.dbc"));
        std::fs::write(&out_path, result.write())
            .with_context(|| format!("writing {}", out_path.display()))?;

        eprintln!(
            "apply: wrote {name}.dbc ({} records)",
            result.record_count()
        );
    }

    Ok(())
}

/// Parse a bundle TOML into table sections.
///
/// The `[bundle]` key is treated as optional metadata and ignored.
/// Every other top-level key is a table name whose value must contain an `entries` array.
fn parse_bundle(raw: &str) -> Result<BundleSection> {
    let top: BTreeMap<String, toml::Value> = toml::from_str(raw).context("parsing bundle TOML")?;

    let mut sections = Vec::new();
    for (key, value) in top {
        if key == "bundle" {
            continue;
        }
        let table = value
            .as_table()
            .ok_or_else(|| anyhow::anyhow!("section '{key}' must be a table"))?;

        let entries_val = table
            .get("entries")
            .ok_or_else(|| anyhow::anyhow!("section '{key}' is missing [[{key}.entries]]"))?;

        let entries_arr = entries_val
            .as_array()
            .ok_or_else(|| anyhow::anyhow!("'{key}.entries' must be an array"))?;

        let mut entries = Vec::new();
        for (i, item) in entries_arr.iter().enumerate() {
            let map = item
                .as_table()
                .ok_or_else(|| anyhow::anyhow!("{key}.entries[{i}] must be a table"))?
                .clone()
                .into_iter()
                .collect::<BTreeMap<String, toml::Value>>();
            entries.push(map);
        }

        if entries.is_empty() {
            bail!("section '{key}' has no entries");
        }

        sections.push((key, entries));
    }

    if sections.is_empty() {
        bail!("bundle contains no table sections");
    }

    Ok(sections)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_bundle_with_meta() {
        let input = r#"
[bundle]
name = "Test Bundle"

[SpellDuration]
[[SpellDuration.entries]]
ID = 1
BaseDuration = 5000
"#;
        let sections = parse_bundle(input).unwrap();
        assert_eq!(sections.len(), 1);
        assert_eq!(sections[0].0, "SpellDuration");
        assert_eq!(sections[0].1.len(), 1);
        assert_eq!(sections[0].1[0]["ID"], toml::Value::Integer(1));
    }

    #[test]
    fn parse_bundle_without_meta() {
        let input = r#"
[SpellDuration]
[[SpellDuration.entries]]
ID = 1
BaseDuration = 5000
"#;
        let sections = parse_bundle(input).unwrap();
        assert_eq!(sections.len(), 1);
        assert_eq!(sections[0].0, "SpellDuration");
    }

    #[test]
    fn parse_bundle_multiple_tables() {
        let input = r#"
[SpellDuration]
[[SpellDuration.entries]]
ID = 1
BaseDuration = 5000

[SpellRadius]
[[SpellRadius.entries]]
ID = 2
Radius = 10.0
"#;
        let sections = parse_bundle(input).unwrap();
        assert_eq!(sections.len(), 2);
        let names: Vec<&str> = sections.iter().map(|(n, _)| n.as_str()).collect();
        assert!(names.contains(&"SpellDuration"));
        assert!(names.contains(&"SpellRadius"));
    }

    #[test]
    fn parse_bundle_empty_fails() {
        let input = r#"
[bundle]
name = "Empty"
"#;
        assert!(parse_bundle(input).is_err());
    }
}
