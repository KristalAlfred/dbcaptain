use crate::{DbcError, DbcHeader, Result};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FieldType {
    /// Opaque 4-byte value (u32, i32, f32, flags, bool, etc.)
    Value,
    /// Byte offset into the string block
    StringRef,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Schema {
    fields: Vec<FieldType>,
}

impl Schema {
    pub fn new(fields: Vec<FieldType>) -> Self {
        Self { fields }
    }

    pub fn field_count(&self) -> usize {
        self.fields.len()
    }

    /// Returns indices of fields that are string references.
    pub fn string_ref_indices(&self) -> impl Iterator<Item = usize> + '_ {
        self.fields
            .iter()
            .enumerate()
            .filter(|(_, ft)| **ft == FieldType::StringRef)
            .map(|(i, _)| i)
    }

    /// Validate that this schema matches the file's field count.
    pub fn validate_against(&self, header: &DbcHeader) -> Result<()> {
        if self.fields.len() != header.field_count as usize {
            return Err(DbcError::SchemaMismatch {
                schema: self.fields.len(),
                file: header.field_count,
            });
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn string_ref_indices() {
        let schema = Schema::new(vec![
            FieldType::Value,
            FieldType::StringRef,
            FieldType::Value,
            FieldType::StringRef,
        ]);
        let indices: Vec<_> = schema.string_ref_indices().collect();
        assert_eq!(indices, vec![1, 3]);
    }

    #[test]
    fn validate_matching_field_count() {
        let schema = Schema::new(vec![FieldType::Value; 5]);
        let header = DbcHeader {
            record_count: 10,
            field_count: 5,
            record_size: 20,
            string_block_size: 1,
        };
        schema.validate_against(&header).unwrap();
    }

    #[test]
    fn validate_mismatched_field_count() {
        let schema = Schema::new(vec![FieldType::Value; 3]);
        let header = DbcHeader {
            record_count: 10,
            field_count: 5,
            record_size: 20,
            string_block_size: 1,
        };
        let err = schema.validate_against(&header).unwrap_err();
        assert!(matches!(err, DbcError::SchemaMismatch { .. }));
    }
}
