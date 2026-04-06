use std::collections::BTreeMap;
use std::path::PathBuf;

use anyhow::{bail, Context, Result};

use dbc_core::{DbcFile, DbcHeader, Record, StringBlockBuilder};
use dbc_schema::{EnumDef, FieldKind, RichSchema};

use crate::interpret::build_field_map;
use crate::schema_registry::SchemaRegistry;

#[derive(serde::Deserialize)]
struct CreateInput {
    entries: Vec<BTreeMap<String, toml::Value>>,
}

pub fn run(input: PathBuf, output: PathBuf, schema_name: String) -> Result<()> {
    let registry = SchemaRegistry::new();
    let schema = registry.get(&schema_name)?;

    let input_str =
        std::fs::read_to_string(&input).with_context(|| format!("reading {}", input.display()))?;
    let create_input: CreateInput = toml::from_str(&input_str).context("parsing input TOML")?;

    let dbc = build_dbc(&create_input.entries, &schema)?;
    let bytes = dbc.write();
    std::fs::write(&output, bytes).with_context(|| format!("writing {}", output.display()))?;

    eprintln!(
        "created {} with {} records",
        output.display(),
        create_input.entries.len()
    );
    Ok(())
}

/// Build a DBC file from TOML entries and a schema.
pub(crate) fn build_dbc(
    entries: &[BTreeMap<String, toml::Value>],
    schema: &RichSchema,
) -> Result<DbcFile> {
    let (records, string_block) = build_records(entries, schema)?;
    let header = DbcHeader {
        record_count: records.len() as u32,
        field_count: schema.field_count() as u32,
        record_size: (schema.field_count() * 4) as u32,
        string_block_size: string_block.data().len() as u32,
    };
    Ok(DbcFile::from_parts(header, records, string_block))
}

fn build_records(
    entries: &[BTreeMap<String, toml::Value>],
    schema: &RichSchema,
) -> Result<(Vec<Record>, dbc_core::StringBlock)> {
    let field_map = build_field_map(schema);
    let field_count = schema.field_count();
    let mut string_builder = StringBlockBuilder::new();
    let mut records = Vec::new();

    let first_field_name = &schema.fields[0].name;

    for (i, entry) in entries.iter().enumerate() {
        let mut fields = vec![0u32; field_count];

        for (name, value) in entry {
            let (col_index, kind, enum_ref) = field_map
                .get(name.as_str())
                .ok_or_else(|| anyhow::anyhow!("entry {i}: unknown field '{name}'"))?;

            match kind {
                FieldKind::Uint32 | FieldKind::Bool32 => {
                    let v = value.as_integer().ok_or_else(|| {
                        anyhow::anyhow!("entry {i}: field '{name}' must be an integer")
                    })?;
                    fields[*col_index] = v as u32;
                }
                FieldKind::Flags => {
                    let v = if let Some(n) = value.as_integer() {
                        n as u32
                    } else if let Some(s) = value.as_str() {
                        let enum_def = resolve_enum_def(enum_ref, schema, name, i)?;
                        resolve_flag_names(s, enum_def, name, i)?
                    } else {
                        bail!("entry {i}: field '{name}' must be an integer or flag string like \"Frost | Arcane\"");
                    };
                    fields[*col_index] = v;
                }
                FieldKind::Enum => {
                    let v = if let Some(n) = value.as_integer() {
                        n as u32
                    } else if let Some(s) = value.as_str() {
                        let enum_def = resolve_enum_def(enum_ref, schema, name, i)?;
                        resolve_enum_name(s, enum_def, name, i)?
                    } else {
                        bail!("entry {i}: field '{name}' must be an integer or enum name");
                    };
                    fields[*col_index] = v;
                }
                FieldKind::Int32 => {
                    let v = value.as_integer().ok_or_else(|| {
                        anyhow::anyhow!("entry {i}: field '{name}' must be an integer")
                    })?;
                    fields[*col_index] = v as i32 as u32;
                }
                FieldKind::Float32 => {
                    let v = value
                        .as_float()
                        .or_else(|| value.as_integer().map(|i| i as f64))
                        .ok_or_else(|| {
                            anyhow::anyhow!("entry {i}: field '{name}' must be a number")
                        })?;
                    fields[*col_index] = (v as f32).to_bits();
                }
                FieldKind::StringRef => {
                    let s = value.as_str().ok_or_else(|| {
                        anyhow::anyhow!("entry {i}: field '{name}' must be a string")
                    })?;
                    let offset = string_builder.insert(s);
                    fields[*col_index] = offset;
                }
                FieldKind::LocaleString { .. } => {
                    let s = value.as_str().ok_or_else(|| {
                        anyhow::anyhow!("entry {i}: field '{name}' must be a string")
                    })?;
                    let offset = string_builder.insert(s);
                    fields[*col_index] = offset;
                }
            }
        }

        if fields[0] == 0 && first_field_name == "ID" && !entry.contains_key("ID") {
            bail!("entry {i}: missing required field 'ID'");
        }

        records.push(Record::new(fields));
    }

    Ok((records, string_builder.finish()))
}

fn resolve_enum_def<'a>(
    enum_ref: &Option<String>,
    schema: &'a RichSchema,
    field_name: &str,
    entry_idx: usize,
) -> Result<&'a EnumDef> {
    let enum_name = enum_ref.as_ref().ok_or_else(|| {
        anyhow::anyhow!("entry {entry_idx}: field '{field_name}' has no enum definition")
    })?;
    schema
        .enums
        .get(enum_name)
        .ok_or_else(|| anyhow::anyhow!("entry {entry_idx}: enum '{enum_name}' not found in schema"))
}

/// Resolve `"Frost | Arcane"` → OR'd bit mask.
fn resolve_flag_names(
    input: &str,
    enum_def: &EnumDef,
    field_name: &str,
    entry_idx: usize,
) -> Result<u32> {
    let mut result = 0u32;
    for part in input.split('|') {
        let name = part.trim();
        if name.is_empty() {
            continue;
        }
        let bit = enum_def.key_by_name(name).ok_or_else(|| {
            let available: Vec<&str> = enum_def.values.values().map(|s| s.as_str()).collect();
            anyhow::anyhow!(
                "entry {entry_idx}: field '{field_name}' unknown flag '{name}', available: {}",
                available.join(", ")
            )
        })?;
        result |= 1 << bit;
    }
    Ok(result)
}

/// Resolve a single enum label → key value.
fn resolve_enum_name(
    name: &str,
    enum_def: &EnumDef,
    field_name: &str,
    entry_idx: usize,
) -> Result<u32> {
    enum_def.key_by_name(name).ok_or_else(|| {
        let available: Vec<&str> = enum_def.values.values().map(|s| s.as_str()).collect();
        anyhow::anyhow!(
            "entry {entry_idx}: field '{field_name}' unknown value '{name}', available: {}",
            available.join(", ")
        )
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use dbc_schema::{EnumDef, RichField, TableMeta};

    fn test_schema_with_enums() -> RichSchema {
        let mut enums = BTreeMap::new();
        enums.insert(
            "SpellSchool".to_string(),
            EnumDef {
                values: BTreeMap::from([
                    (0, "Physical".to_string()),
                    (1, "Holy".to_string()),
                    (2, "Fire".to_string()),
                    (3, "Nature".to_string()),
                    (4, "Frost".to_string()),
                    (5, "Shadow".to_string()),
                    (6, "Arcane".to_string()),
                ]),
            },
        );
        enums.insert(
            "DispelType".to_string(),
            EnumDef {
                values: BTreeMap::from([
                    (0, "None".to_string()),
                    (1, "Magic".to_string()),
                    (2, "Curse".to_string()),
                    (3, "Disease".to_string()),
                    (4, "Poison".to_string()),
                ]),
            },
        );

        RichSchema {
            table: TableMeta {
                name: "Test".to_string(),
                build: "3.3.5a".to_string(),
                record_size: Some(16),
            },
            fields: vec![
                RichField {
                    name: "ID".to_string(),
                    kind: FieldKind::Uint32,
                    description: None,
                    enum_ref: None,
                },
                RichField {
                    name: "SchoolMask".to_string(),
                    kind: FieldKind::Flags,
                    description: None,
                    enum_ref: Some("SpellSchool".to_string()),
                },
                RichField {
                    name: "Dispel".to_string(),
                    kind: FieldKind::Enum,
                    description: None,
                    enum_ref: Some("DispelType".to_string()),
                },
                RichField {
                    name: "Duration".to_string(),
                    kind: FieldKind::Uint32,
                    description: None,
                    enum_ref: None,
                },
            ],
            enums,
        }
    }

    #[test]
    fn create_with_named_flags() {
        let schema = test_schema_with_enums();
        let entries = vec![BTreeMap::from([
            ("ID".to_string(), toml::Value::Integer(1)),
            (
                "SchoolMask".to_string(),
                toml::Value::String("Frost | Arcane".to_string()),
            ),
            ("Dispel".to_string(), toml::Value::Integer(0)),
            ("Duration".to_string(), toml::Value::Integer(5000)),
        ])];

        let (records, _) = build_records(&entries, &schema).unwrap();
        assert_eq!(records.len(), 1);
        // Frost=bit4, Arcane=bit6 → (1<<4)|(1<<6) = 16+64 = 80
        assert_eq!(records[0].get(1), Some(80));
    }

    #[test]
    fn create_with_named_enum() {
        let schema = test_schema_with_enums();
        let entries = vec![BTreeMap::from([
            ("ID".to_string(), toml::Value::Integer(1)),
            ("SchoolMask".to_string(), toml::Value::Integer(0)),
            (
                "Dispel".to_string(),
                toml::Value::String("Magic".to_string()),
            ),
            ("Duration".to_string(), toml::Value::Integer(5000)),
        ])];

        let (records, _) = build_records(&entries, &schema).unwrap();
        assert_eq!(records[0].get(2), Some(1));
    }

    #[test]
    fn create_with_integer_flags_still_works() {
        let schema = test_schema_with_enums();
        let entries = vec![BTreeMap::from([
            ("ID".to_string(), toml::Value::Integer(1)),
            ("SchoolMask".to_string(), toml::Value::Integer(80)),
            ("Dispel".to_string(), toml::Value::Integer(1)),
            ("Duration".to_string(), toml::Value::Integer(5000)),
        ])];

        let (records, _) = build_records(&entries, &schema).unwrap();
        assert_eq!(records[0].get(1), Some(80));
        assert_eq!(records[0].get(2), Some(1));
    }

    #[test]
    fn create_with_unknown_flag_name_errors() {
        let schema = test_schema_with_enums();
        let entries = vec![BTreeMap::from([
            ("ID".to_string(), toml::Value::Integer(1)),
            (
                "SchoolMask".to_string(),
                toml::Value::String("Frost | Void".to_string()),
            ),
            ("Dispel".to_string(), toml::Value::Integer(0)),
            ("Duration".to_string(), toml::Value::Integer(5000)),
        ])];

        let err = build_records(&entries, &schema).unwrap_err();
        let msg = err.to_string();
        assert!(
            msg.contains("Void"),
            "error should mention unknown name: {msg}"
        );
        assert!(
            msg.contains("available"),
            "error should list available values: {msg}"
        );
    }

    #[test]
    fn create_with_unknown_enum_name_errors() {
        let schema = test_schema_with_enums();
        let entries = vec![BTreeMap::from([
            ("ID".to_string(), toml::Value::Integer(1)),
            ("SchoolMask".to_string(), toml::Value::Integer(0)),
            (
                "Dispel".to_string(),
                toml::Value::String("Banish".to_string()),
            ),
            ("Duration".to_string(), toml::Value::Integer(5000)),
        ])];

        let err = build_records(&entries, &schema).unwrap_err();
        let msg = err.to_string();
        assert!(
            msg.contains("Banish"),
            "error should mention unknown name: {msg}"
        );
    }

    #[test]
    fn create_allows_zero_first_field_when_not_named_id() {
        let schema = RichSchema {
            table: TableMeta {
                name: "TestSubClass".to_string(),
                build: "3.3.5a".to_string(),
                record_size: Some(12),
            },
            fields: vec![
                RichField {
                    name: "ClassID".to_string(),
                    kind: FieldKind::Uint32,
                    description: None,
                    enum_ref: None,
                },
                RichField {
                    name: "SubClassID".to_string(),
                    kind: FieldKind::Uint32,
                    description: None,
                    enum_ref: None,
                },
                RichField {
                    name: "Flags".to_string(),
                    kind: FieldKind::Uint32,
                    description: None,
                    enum_ref: None,
                },
            ],
            enums: BTreeMap::new(),
        };

        let entries = vec![BTreeMap::from([
            ("ClassID".to_string(), toml::Value::Integer(0)),
            ("SubClassID".to_string(), toml::Value::Integer(1)),
            ("Flags".to_string(), toml::Value::Integer(0)),
        ])];

        let (records, _) = build_records(&entries, &schema).unwrap();
        assert_eq!(records.len(), 1);
        assert_eq!(records[0].get(0), Some(0));
        assert_eq!(records[0].get(1), Some(1));
    }
}
