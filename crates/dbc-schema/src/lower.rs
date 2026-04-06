use dbc_core::{FieldType, Schema};

use crate::types::{FieldKind, RichSchema};

/// Convert a RichSchema into a flat dbc_core::Schema for merge operations.
pub fn lower(rich: &RichSchema) -> Schema {
    let mut fields = Vec::with_capacity(rich.field_count());
    for rf in &rich.fields {
        match rf.kind {
            FieldKind::LocaleString { locales } => {
                for _ in 0..locales {
                    fields.push(FieldType::StringRef);
                }
                let flag_count = 17 - locales as usize;
                for _ in 0..flag_count {
                    fields.push(FieldType::Value);
                }
            }
            FieldKind::StringRef => fields.push(FieldType::StringRef),
            _ => fields.push(FieldType::Value),
        }
    }
    Schema::new(fields)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::loader::load_from_str;
    use pretty_assertions::assert_eq;

    #[test]
    fn lowered_string_ref_indices() {
        let toml = r#"
[table]
name = "Test"
build = "3.3.5a"

[[fields]]
name = "ID"
type = "uint32"

[[fields]]
name = "SomeRef"
type = "string_ref"

[[fields]]
name = "Name"
type = "locale_string"
locales = 9
"#;
        let rich = load_from_str(toml).unwrap();
        let core = lower(&rich);

        assert_eq!(core.field_count(), 19); // 1 + 1 + 17

        let string_ref_indices: Vec<_> = core.string_ref_indices().collect();
        // Index 1 = SomeRef, indices 2..=10 = Name locale strings (9 refs)
        assert_eq!(string_ref_indices, vec![1, 2, 3, 4, 5, 6, 7, 8, 9, 10]);
    }

    #[test]
    fn lowered_locale_16_string_ref_indices() {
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
        let rich = load_from_str(toml).unwrap();
        let core = lower(&rich);

        assert_eq!(core.field_count(), 18); // 1 + 17

        let string_ref_indices: Vec<_> = core.string_ref_indices().collect();
        // Indices 1..=16 = 16 string refs, index 17 = flag (Value)
        let expected: Vec<usize> = (1..=16).collect();
        assert_eq!(string_ref_indices, expected);
    }
}
