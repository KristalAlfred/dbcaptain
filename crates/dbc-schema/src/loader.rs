use std::collections::BTreeMap;
use std::path::Path;

use serde::Deserialize;

use crate::error::{Result, SchemaError};
use crate::types::{EnumDef, FieldKind, RichField, RichSchema, TableMeta};

// --- Raw serde structs ---

#[derive(Deserialize)]
struct RawSchema {
    table: RawTableMeta,
    #[serde(default)]
    fields: Vec<RawField>,
    enums: Option<BTreeMap<String, BTreeMap<String, String>>>,
}

#[derive(Deserialize)]
struct RawTableMeta {
    name: String,
    build: String,
    record_size: Option<u32>,
}

#[derive(Deserialize)]
struct RawField {
    name: String,
    r#type: String,
    description: Option<String>,
    locales: Option<u8>,
    r#enum: Option<String>,
}

// --- Public API ---

pub fn load_from_str(toml_str: &str) -> Result<RichSchema> {
    let raw: RawSchema = toml::from_str(toml_str)?;
    convert(raw)
}

pub fn load_from_path(path: &Path) -> Result<RichSchema> {
    let content = std::fs::read_to_string(path)?;
    load_from_str(&content)
}

// --- Conversion ---

fn convert(raw: RawSchema) -> Result<RichSchema> {
    if raw.fields.is_empty() {
        return Err(SchemaError::EmptySchema);
    }

    let fields: Vec<RichField> = raw
        .fields
        .into_iter()
        .map(convert_field)
        .collect::<Result<Vec<_>>>()?;

    let enums = raw
        .enums
        .unwrap_or_default()
        .into_iter()
        .map(|(name, raw_values)| {
            let values = raw_values
                .into_iter()
                .map(|(k, v)| (k.parse::<u32>().unwrap(), v))
                .collect();
            (name, EnumDef { values })
        })
        .collect();

    let schema = RichSchema {
        table: TableMeta {
            name: raw.table.name,
            build: raw.table.build,
            record_size: raw.table.record_size,
        },
        fields,
        enums,
    };

    if let Some(expected) = schema.table.record_size {
        let actual = schema.field_count() as u32 * 4;
        if actual != expected {
            return Err(SchemaError::RecordSizeMismatch { expected, actual });
        }
    }

    Ok(schema)
}

fn convert_field(raw: RawField) -> Result<RichField> {
    let kind = match raw.r#type.as_str() {
        "uint32" => FieldKind::Uint32,
        "int32" => FieldKind::Int32,
        "float32" => FieldKind::Float32,
        "string_ref" => FieldKind::StringRef,
        "flags" => FieldKind::Flags,
        "bool32" => FieldKind::Bool32,
        "enum" => FieldKind::Enum,
        "locale_string" => {
            let locales = raw.locales.unwrap_or(9);
            if locales != 9 && locales != 16 {
                return Err(SchemaError::InvalidLocaleCount {
                    name: raw.name,
                    count: locales,
                });
            }
            FieldKind::LocaleString { locales }
        }
        other => {
            return Err(SchemaError::InvalidFieldType {
                name: raw.name,
                kind: other.to_string(),
            });
        }
    };

    Ok(RichField {
        name: raw.name,
        kind,
        description: raw.description,
        enum_ref: raw.r#enum,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use pretty_assertions::assert_eq;

    #[test]
    fn parse_spell_duration() {
        let toml = r#"
[table]
name = "SpellDuration"
build = "3.3.5a"
record_size = 16

[[fields]]
name = "ID"
type = "uint32"
description = "Primary key"

[[fields]]
name = "BaseDuration"
type = "uint32"

[[fields]]
name = "PerLevel"
type = "int32"

[[fields]]
name = "MaximumDuration"
type = "int32"
"#;
        let schema = load_from_str(toml).unwrap();
        assert_eq!(schema.fields.len(), 4);
        assert_eq!(schema.table.name, "SpellDuration");
        assert_eq!(schema.fields[0].kind, FieldKind::Uint32);
        assert_eq!(schema.fields[2].kind, FieldKind::Int32);
        assert_eq!(schema.field_count(), 4);
    }

    #[test]
    fn locale_string_9_expands_to_17() {
        let toml = r#"
[table]
name = "Test"
build = "3.3.5a"

[[fields]]
name = "ID"
type = "uint32"

[[fields]]
name = "Name"
type = "locale_string"
locales = 9
"#;
        let schema = load_from_str(toml).unwrap();
        assert_eq!(schema.field_count(), 18); // 1 + 17
    }

    #[test]
    fn locale_string_16_expands_to_17() {
        let toml = r#"
[table]
name = "Test"
build = "3.3.5a"

[[fields]]
name = "ID"
type = "uint32"

[[fields]]
name = "Name"
type = "locale_string"
locales = 16
"#;
        let schema = load_from_str(toml).unwrap();
        assert_eq!(schema.field_count(), 18); // 1 + 17
    }

    #[test]
    fn record_size_mismatch_is_caught() {
        let toml = r#"
[table]
name = "Bad"
build = "3.3.5a"
record_size = 99

[[fields]]
name = "ID"
type = "uint32"
"#;
        let err = load_from_str(toml).unwrap_err();
        assert!(matches!(err, SchemaError::RecordSizeMismatch { .. }));
    }

    #[test]
    fn enum_definitions_parsed() {
        let toml = r#"
[table]
name = "Test"
build = "3.3.5a"

[[fields]]
name = "School"
type = "flags"
enum = "SpellSchool"

[enums.SpellSchool]
0 = "Physical"
1 = "Holy"
2 = "Fire"
"#;
        let schema = load_from_str(toml).unwrap();
        assert_eq!(schema.enums.len(), 1);
        let school = &schema.enums["SpellSchool"];
        assert_eq!(school.values[&0], "Physical");
        assert_eq!(school.values[&2], "Fire");
        assert_eq!(schema.fields[0].enum_ref.as_deref(), Some("SpellSchool"));
    }

    #[test]
    fn invalid_field_type_rejected() {
        let toml = r#"
[table]
name = "Bad"
build = "3.3.5a"

[[fields]]
name = "X"
type = "varchar"
"#;
        let err = load_from_str(toml).unwrap_err();
        assert!(matches!(err, SchemaError::InvalidFieldType { .. }));
    }

    #[test]
    fn invalid_locale_count_rejected() {
        let toml = r#"
[table]
name = "Bad"
build = "3.3.5a"

[[fields]]
name = "X"
type = "locale_string"
locales = 5
"#;
        let err = load_from_str(toml).unwrap_err();
        assert!(matches!(err, SchemaError::InvalidLocaleCount { .. }));
    }

    #[test]
    fn empty_schema_rejected() {
        let toml = r#"
[table]
name = "Empty"
build = "3.3.5a"
fields = []
"#;
        let err = load_from_str(toml).unwrap_err();
        assert!(matches!(err, SchemaError::EmptySchema));
    }
}
