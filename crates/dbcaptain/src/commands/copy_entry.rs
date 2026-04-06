use std::path::PathBuf;

use anyhow::{Context, Result};

use dbc_core::DbcFile;

use crate::interpret::{interpret_record, FieldValue, InterpretedRecord};
use crate::schema_registry::SchemaRegistry;

pub fn run(file: PathBuf, schema_name: String, id: u32, output: Option<PathBuf>) -> Result<()> {
    let registry = SchemaRegistry::new();
    let schema = registry.get(&schema_name)?;

    let data = std::fs::read(&file).with_context(|| format!("reading {}", file.display()))?;
    let dbc = DbcFile::read(&data).with_context(|| format!("parsing {}", file.display()))?;

    schema
        .to_core_schema()
        .validate_against(dbc.header())
        .context("schema does not match DBC header")?;

    let record = dbc
        .records()
        .iter()
        .find(|r| r.id() == id)
        .ok_or_else(|| anyhow::anyhow!("no record with ID {id}"))?;

    let interpreted = interpret_record(record, &dbc, &schema)?;
    let toml_str = to_create_toml(&interpreted);

    match output {
        Some(path) => {
            std::fs::write(&path, &toml_str)
                .with_context(|| format!("writing {}", path.display()))?;
            eprintln!("wrote record {id} to {}", path.display());
        }
        None => print!("{toml_str}"),
    }

    Ok(())
}

/// Convert an interpreted record to a create-compatible TOML string.
pub fn to_create_toml(record: &InterpretedRecord) -> String {
    let mut lines = vec!["[[entries]]".to_string()];

    for (name, value) in &record.fields {
        let toml_value = match value {
            FieldValue::Uint32(v) => format!("{v}"),
            FieldValue::Int32(v) => format!("{v}"),
            FieldValue::Float32(v) => format_float(*v),
            FieldValue::String(s) => format!("{:?}", s),
            FieldValue::Bool(b) => format!("{}", if *b { 1 } else { 0 }),
            FieldValue::Flags { raw, labels } => {
                if labels.is_empty() {
                    format!("{raw}")
                } else {
                    format!("{:?}", labels.join(" | "))
                }
            }
            FieldValue::Enum { raw, label } => match label {
                Some(l) => format!("{:?}", l),
                None => format!("{raw}"),
            },
        };
        lines.push(format!("{name} = {toml_value}"));
    }

    lines.push(String::new());
    lines.join("\n")
}

fn format_float(v: f32) -> String {
    if v.fract() == 0.0 && v.is_finite() {
        format!("{v:.1}")
    } else {
        format!("{v}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn to_create_toml_basic_fields() {
        let record = InterpretedRecord {
            id: 1,
            fields: vec![
                ("ID".to_string(), FieldValue::Uint32(1)),
                ("BaseDuration".to_string(), FieldValue::Uint32(5000)),
                ("PerLevel".to_string(), FieldValue::Int32(-100)),
                ("MaxDuration".to_string(), FieldValue::Int32(30000)),
            ],
        };

        let toml = to_create_toml(&record);
        assert!(toml.starts_with("[[entries]]"));
        assert!(toml.contains("ID = 1"));
        assert!(toml.contains("BaseDuration = 5000"));
        assert!(toml.contains("PerLevel = -100"));
    }

    #[test]
    fn to_create_toml_flags_with_labels() {
        let record = InterpretedRecord {
            id: 1,
            fields: vec![
                ("ID".to_string(), FieldValue::Uint32(1)),
                (
                    "SchoolMask".to_string(),
                    FieldValue::Flags {
                        raw: 80,
                        labels: vec!["Frost".to_string(), "Arcane".to_string()],
                    },
                ),
            ],
        };

        let toml = to_create_toml(&record);
        assert!(toml.contains(r#"SchoolMask = "Frost | Arcane""#));
    }

    #[test]
    fn to_create_toml_flags_without_labels() {
        let record = InterpretedRecord {
            id: 1,
            fields: vec![
                ("ID".to_string(), FieldValue::Uint32(1)),
                (
                    "Flags".to_string(),
                    FieldValue::Flags {
                        raw: 42,
                        labels: vec![],
                    },
                ),
            ],
        };

        let toml = to_create_toml(&record);
        assert!(toml.contains("Flags = 42"));
    }

    #[test]
    fn to_create_toml_enum_with_label() {
        let record = InterpretedRecord {
            id: 1,
            fields: vec![
                ("ID".to_string(), FieldValue::Uint32(1)),
                (
                    "Dispel".to_string(),
                    FieldValue::Enum {
                        raw: 1,
                        label: Some("Magic".to_string()),
                    },
                ),
            ],
        };

        let toml = to_create_toml(&record);
        assert!(toml.contains(r#"Dispel = "Magic""#));
    }

    #[test]
    fn to_create_toml_enum_without_label() {
        let record = InterpretedRecord {
            id: 1,
            fields: vec![
                ("ID".to_string(), FieldValue::Uint32(1)),
                (
                    "Type".to_string(),
                    FieldValue::Enum {
                        raw: 7,
                        label: None,
                    },
                ),
            ],
        };

        let toml = to_create_toml(&record);
        assert!(toml.contains("Type = 7"));
    }

    #[test]
    fn to_create_toml_bool_as_integer() {
        let record = InterpretedRecord {
            id: 1,
            fields: vec![
                ("ID".to_string(), FieldValue::Uint32(1)),
                ("Active".to_string(), FieldValue::Bool(true)),
            ],
        };

        let toml = to_create_toml(&record);
        assert!(toml.contains("Active = 1"));
    }

    #[test]
    fn to_create_toml_string_is_quoted() {
        let record = InterpretedRecord {
            id: 1,
            fields: vec![
                ("ID".to_string(), FieldValue::Uint32(1)),
                (
                    "Name".to_string(),
                    FieldValue::String("Fireball".to_string()),
                ),
            ],
        };

        let toml = to_create_toml(&record);
        assert!(toml.contains(r#"Name = "Fireball""#));
    }

    #[test]
    fn to_create_toml_float_formatting() {
        let record = InterpretedRecord {
            id: 1,
            fields: vec![
                ("ID".to_string(), FieldValue::Uint32(1)),
                ("Radius".to_string(), FieldValue::Float32(5.0)),
                ("Scale".to_string(), FieldValue::Float32(1.5)),
            ],
        };

        let toml = to_create_toml(&record);
        assert!(toml.contains("Radius = 5.0"));
        assert!(toml.contains("Scale = 1.5"));
    }
}
