use std::collections::BTreeMap;
use std::fmt;

use anyhow::Result;
use dbc_core::DbcFile;
use dbc_core::Record;
use dbc_schema::{FieldKind, RichSchema};
use serde::ser::SerializeMap;
use serde::{Serialize, Serializer};

#[derive(Debug, Clone)]
pub enum FieldValue {
    Uint32(u32),
    Int32(i32),
    Float32(f32),
    String(String),
    Bool(bool),
    Flags { raw: u32, labels: Vec<String> },
    Enum { raw: u32, label: Option<String> },
}

impl fmt::Display for FieldValue {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            FieldValue::Uint32(v) => write!(f, "{v}"),
            FieldValue::Int32(v) => write!(f, "{v}"),
            FieldValue::Float32(v) => write!(f, "{v}"),
            FieldValue::String(s) => write!(f, "{s}"),
            FieldValue::Bool(b) => write!(f, "{b}"),
            FieldValue::Flags { raw, labels } => {
                if labels.is_empty() {
                    write!(f, "0x{raw:08X}")
                } else {
                    write!(f, "0x{raw:08X} ({})", labels.join("|"))
                }
            }
            FieldValue::Enum { raw, label } => match label {
                Some(l) => write!(f, "{l} ({raw})"),
                None => write!(f, "{raw}"),
            },
        }
    }
}

impl Serialize for FieldValue {
    fn serialize<S: Serializer>(&self, serializer: S) -> std::result::Result<S::Ok, S::Error> {
        match self {
            FieldValue::Uint32(v) => serializer.serialize_u32(*v),
            FieldValue::Int32(v) => serializer.serialize_i32(*v),
            FieldValue::Float32(v) => serializer.serialize_f32(*v),
            FieldValue::String(s) => serializer.serialize_str(s),
            FieldValue::Bool(b) => serializer.serialize_bool(*b),
            FieldValue::Flags { raw, .. } => serializer.serialize_u32(*raw),
            FieldValue::Enum { raw, .. } => serializer.serialize_u32(*raw),
        }
    }
}

#[derive(Debug, Clone)]
pub struct InterpretedRecord {
    pub id: u32,
    pub fields: Vec<(String, FieldValue)>,
}

impl Serialize for InterpretedRecord {
    fn serialize<S: Serializer>(&self, serializer: S) -> std::result::Result<S::Ok, S::Error> {
        let mut map = serializer.serialize_map(Some(self.fields.len()))?;
        for (name, value) in &self.fields {
            map.serialize_entry(name, value)?;
        }
        map.end()
    }
}

/// Interpret a raw record into named, typed fields.
/// For LocaleString fields, only the first locale (enUS) is shown.
pub fn interpret_record(
    record: &Record,
    dbc: &DbcFile,
    schema: &RichSchema,
) -> Result<InterpretedRecord> {
    let mut fields = Vec::new();
    let mut col = 0;

    for field in &schema.fields {
        let raw = record.get(col).ok_or_else(|| {
            anyhow::anyhow!("field '{}' at column {col} out of bounds", field.name)
        })?;

        let value = match field.kind {
            FieldKind::Uint32 => FieldValue::Uint32(raw),
            FieldKind::Int32 => FieldValue::Int32(raw as i32),
            FieldKind::Float32 => FieldValue::Float32(f32::from_bits(raw)),
            FieldKind::StringRef => {
                let s = dbc.string(raw)?;
                FieldValue::String(s.to_string())
            }
            FieldKind::Bool32 => FieldValue::Bool(raw != 0),
            FieldKind::Flags => {
                let labels = resolve_flag_labels(raw, &field.enum_ref, schema);
                FieldValue::Flags { raw, labels }
            }
            FieldKind::Enum => {
                let label = resolve_enum_label(raw, &field.enum_ref, schema);
                FieldValue::Enum { raw, label }
            }
            FieldKind::LocaleString { .. } => {
                // Only show first locale (enUS)
                let s = dbc.string(raw)?;
                FieldValue::String(s.to_string())
            }
        };

        fields.push((field.name.clone(), value));
        col += field.kind.column_count();
    }

    Ok(InterpretedRecord {
        id: record.id(),
        fields,
    })
}

fn resolve_enum_label(raw: u32, enum_ref: &Option<String>, schema: &RichSchema) -> Option<String> {
    let enum_name = enum_ref.as_ref()?;
    let enum_def = schema.enums.get(enum_name)?;
    enum_def.values.get(&raw).cloned()
}

fn resolve_flag_labels(raw: u32, enum_ref: &Option<String>, schema: &RichSchema) -> Vec<String> {
    let Some(enum_name) = enum_ref.as_ref() else {
        return Vec::new();
    };
    let Some(enum_def) = schema.enums.get(enum_name) else {
        return Vec::new();
    };

    let mut labels = Vec::new();
    for (bit, label) in &enum_def.values {
        if *bit < 32 && (raw & (1 << bit)) != 0 {
            labels.push(label.clone());
        }
    }
    labels
}

/// Build a mapping from field name → (first column index, field kind, optional enum ref).
/// Used by the create command to map TOML field names to DBC columns.
pub fn build_field_map(
    schema: &RichSchema,
) -> BTreeMap<String, (usize, FieldKind, Option<String>)> {
    let mut map = BTreeMap::new();
    let mut col = 0;
    for field in &schema.fields {
        map.insert(
            field.name.clone(),
            (col, field.kind, field.enum_ref.clone()),
        );
        col += field.kind.column_count();
    }
    map
}

#[cfg(test)]
mod tests {
    use super::*;
    use dbc_core::{DbcHeader, Record, StringBlockBuilder};
    use dbc_schema::{RichField, TableMeta};

    fn make_simple_schema() -> RichSchema {
        RichSchema {
            table: TableMeta {
                name: "Test".to_string(),
                build: "3.3.5a".to_string(),
                record_size: Some(12),
            },
            fields: vec![
                RichField {
                    name: "ID".to_string(),
                    kind: FieldKind::Uint32,
                    description: None,
                    enum_ref: None,
                },
                RichField {
                    name: "Value".to_string(),
                    kind: FieldKind::Int32,
                    description: None,
                    enum_ref: None,
                },
                RichField {
                    name: "Scale".to_string(),
                    kind: FieldKind::Float32,
                    description: None,
                    enum_ref: None,
                },
            ],
            enums: BTreeMap::new(),
        }
    }

    fn make_dbc(fields_per_record: &[Vec<u32>], strings: &[&str]) -> DbcFile {
        let mut builder = StringBlockBuilder::new();
        for s in strings {
            builder.insert(s);
        }
        let string_block = builder.finish();
        let field_count = fields_per_record.first().map(|f| f.len()).unwrap_or(1) as u32;
        let records: Vec<Record> = fields_per_record
            .iter()
            .map(|f| Record::new(f.clone()))
            .collect();
        let header = DbcHeader {
            record_count: records.len() as u32,
            field_count,
            record_size: field_count * 4,
            string_block_size: string_block.data().len() as u32,
        };
        DbcFile::from_parts(header, records, string_block)
    }

    #[test]
    fn interpret_simple_record() {
        let schema = make_simple_schema();
        let dbc = make_dbc(&[vec![1, (-5i32 as u32), 1.5f32.to_bits()]], &[]);
        let record = &dbc.records()[0];
        let interpreted = interpret_record(record, &dbc, &schema).unwrap();

        assert_eq!(interpreted.id, 1);
        assert_eq!(interpreted.fields.len(), 3);
        assert_eq!(interpreted.fields[0].0, "ID");
        assert!(matches!(interpreted.fields[0].1, FieldValue::Uint32(1)));
        assert!(matches!(interpreted.fields[1].1, FieldValue::Int32(-5)));
        assert!(
            matches!(interpreted.fields[2].1, FieldValue::Float32(v) if (v - 1.5).abs() < f32::EPSILON)
        );
    }

    #[test]
    fn build_field_map_tracks_columns() {
        let schema = RichSchema {
            table: TableMeta {
                name: "Test".to_string(),
                build: "3.3.5a".to_string(),
                record_size: None,
            },
            fields: vec![
                RichField {
                    name: "ID".to_string(),
                    kind: FieldKind::Uint32,
                    description: None,
                    enum_ref: None,
                },
                RichField {
                    name: "Name".to_string(),
                    kind: FieldKind::LocaleString { locales: 16 },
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

        let map = build_field_map(&schema);
        assert_eq!(map["ID"].0, 0);
        assert_eq!(map["Name"].0, 1);
        assert_eq!(map["Flags"].0, 18); // 1 + 17 = 18
    }

    #[test]
    fn build_field_map_includes_enum_ref() {
        let schema = RichSchema {
            table: TableMeta {
                name: "Test".to_string(),
                build: "3.3.5a".to_string(),
                record_size: None,
            },
            fields: vec![
                RichField {
                    name: "ID".to_string(),
                    kind: FieldKind::Uint32,
                    description: None,
                    enum_ref: None,
                },
                RichField {
                    name: "School".to_string(),
                    kind: FieldKind::Flags,
                    description: None,
                    enum_ref: Some("SpellSchool".to_string()),
                },
            ],
            enums: BTreeMap::new(),
        };

        let map = build_field_map(&schema);
        assert_eq!(map["ID"].2, None);
        assert_eq!(map["School"].2, Some("SpellSchool".to_string()));
    }
}
