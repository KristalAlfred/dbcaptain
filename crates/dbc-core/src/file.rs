use std::collections::BTreeMap;

use crate::{DbcError, DbcHeader, Record, Result, Schema, StringBlock, StringBlockBuilder};

const HEADER_SIZE: usize = 20;

#[derive(Debug, Clone)]
pub struct DbcFile {
    header: DbcHeader,
    records: Vec<Record>,
    string_block: StringBlock,
}

impl DbcFile {
    /// Parse a DBC file from raw bytes.
    pub fn read(data: &[u8]) -> Result<Self> {
        let header = DbcHeader::read(data)?;

        let expected_size = header.expected_file_size();
        if data.len() != expected_size {
            return Err(DbcError::SizeMismatch {
                expected: expected_size,
                actual: data.len(),
            });
        }

        let record_region_size = header.record_count as usize * header.record_size as usize;
        let record_data = &data[HEADER_SIZE..HEADER_SIZE + record_region_size];
        let string_data = &data[HEADER_SIZE + record_region_size..];

        let field_count = header.field_count as usize;
        let record_size = header.record_size as usize;

        let mut records = Vec::with_capacity(header.record_count as usize);
        for i in 0..header.record_count as usize {
            let start = i * record_size;
            let record =
                Record::from_raw_bytes(&record_data[start..start + record_size], field_count)?;
            records.push(record);
        }

        let string_block = StringBlock::from_bytes(string_data.to_vec());

        Ok(Self {
            header,
            records,
            string_block,
        })
    }

    /// Serialize this DBC file to bytes.
    pub fn write(&self) -> Vec<u8> {
        let record_bytes: Vec<u8> = self.records.iter().flat_map(|r| r.to_bytes()).collect();
        let string_bytes = self.string_block.to_bytes();

        let header = DbcHeader {
            record_count: self.records.len() as u32,
            field_count: self.header.field_count,
            record_size: self.header.record_size,
            string_block_size: string_bytes.len() as u32,
        };

        let mut out = header.write();
        out.extend_from_slice(&record_bytes);
        out.extend_from_slice(&string_bytes);
        out
    }

    /// Merge base (self) with a patch file, using the schema to remap string offsets.
    pub fn merge(&self, patch: &DbcFile, schema: &Schema) -> Result<DbcFile> {
        if self.header.field_count != patch.header.field_count {
            return Err(DbcError::FieldCountMismatch {
                base: self.header.field_count,
                patch: patch.header.field_count,
            });
        }

        schema.validate_against(&self.header)?;

        let string_ref_indices: Vec<usize> = schema.string_ref_indices().collect();
        let mut builder = StringBlockBuilder::new();
        let mut by_id: BTreeMap<u32, Record> = BTreeMap::new();

        for record in &self.records {
            let remapped = remap_record(
                record,
                &self.string_block,
                &mut builder,
                &string_ref_indices,
            )?;
            by_id.insert(remapped.id(), remapped);
        }

        for record in &patch.records {
            let remapped = remap_record(
                record,
                &patch.string_block,
                &mut builder,
                &string_ref_indices,
            )?;
            by_id.insert(remapped.id(), remapped);
        }

        let records: Vec<Record> = by_id.into_values().collect();
        let string_block = builder.finish();

        let header = DbcHeader {
            record_count: records.len() as u32,
            field_count: self.header.field_count,
            record_size: self.header.record_size,
            string_block_size: string_block.data().len() as u32,
        };

        Ok(DbcFile {
            header,
            records,
            string_block,
        })
    }

    /// Construct a DBC file from pre-built parts.
    pub fn from_parts(header: DbcHeader, records: Vec<Record>, string_block: StringBlock) -> Self {
        Self {
            header,
            records,
            string_block,
        }
    }

    pub fn header(&self) -> &DbcHeader {
        &self.header
    }

    pub fn records(&self) -> &[Record] {
        &self.records
    }

    pub fn record_count(&self) -> u32 {
        self.records.len() as u32
    }

    pub fn field_count(&self) -> u32 {
        self.header.field_count
    }

    /// Resolve a string offset in this file's string block.
    pub fn string(&self, offset: u32) -> Result<&str> {
        self.string_block.get(offset)
    }

    pub fn string_block(&self) -> &StringBlock {
        &self.string_block
    }
}

fn remap_record(
    record: &Record,
    source_block: &StringBlock,
    builder: &mut StringBlockBuilder,
    string_ref_indices: &[usize],
) -> Result<Record> {
    let mut fields: Vec<u32> = record.fields().to_vec();

    for &idx in string_ref_indices {
        let old_offset = fields[idx];
        let s = source_block.get(old_offset)?;
        let new_offset = builder.insert(s);
        fields[idx] = new_offset;
    }

    Ok(Record::new(fields))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::FieldType;
    use pretty_assertions::assert_eq;

    fn build_dbc(records: &[(u32, &str)], field_types: &[FieldType]) -> Vec<u8> {
        let field_count = field_types.len() as u32;
        let mut string_builder = StringBlockBuilder::new();
        let string_ref_indices: Vec<usize> = field_types
            .iter()
            .enumerate()
            .filter(|(_, ft)| **ft == FieldType::StringRef)
            .map(|(i, _)| i)
            .collect();

        let mut record_data = Vec::new();
        for &(id, name) in records {
            let name_offset = string_builder.insert(name);
            let mut fields = vec![0u32; field_count as usize];
            fields[0] = id;
            if let Some(&str_idx) = string_ref_indices.first() {
                fields[str_idx] = name_offset;
            }
            for &f in &fields {
                record_data.extend_from_slice(&f.to_le_bytes());
            }
        }

        let string_block = string_builder.finish();
        let string_bytes = string_block.to_bytes();

        let header = DbcHeader {
            record_count: records.len() as u32,
            field_count,
            record_size: field_count * 4,
            string_block_size: string_bytes.len() as u32,
        };

        let mut out = header.write();
        out.extend_from_slice(&record_data);
        out.extend_from_slice(&string_bytes);
        out
    }

    #[test]
    fn read_valid_file() {
        let data = build_dbc(
            &[(1, "hello"), (2, "world")],
            &[FieldType::Value, FieldType::StringRef],
        );
        let file = DbcFile::read(&data).unwrap();
        assert_eq!(file.record_count(), 2);
        assert_eq!(file.field_count(), 2);
        assert_eq!(file.records()[0].id(), 1);
        assert_eq!(file.records()[1].id(), 2);
    }

    #[test]
    fn read_reject_truncated() {
        let data = build_dbc(&[(1, "hello")], &[FieldType::Value, FieldType::StringRef]);
        let err = DbcFile::read(&data[..data.len() - 1]).unwrap_err();
        assert!(matches!(err, DbcError::SizeMismatch { .. }));
    }

    #[test]
    fn read_empty_file() {
        let data = build_dbc(&[], &[FieldType::Value, FieldType::StringRef]);
        let file = DbcFile::read(&data).unwrap();
        assert_eq!(file.record_count(), 0);
    }

    #[test]
    fn write_round_trip() {
        let data = build_dbc(
            &[(1, "hello"), (2, "world")],
            &[FieldType::Value, FieldType::StringRef],
        );
        let file = DbcFile::read(&data).unwrap();
        let written = file.write();
        assert_eq!(data, written);
    }

    #[test]
    fn write_empty_round_trip() {
        let data = build_dbc(&[], &[FieldType::Value, FieldType::StringRef]);
        let file = DbcFile::read(&data).unwrap();
        let written = file.write();
        assert_eq!(data, written);
    }

    #[test]
    fn merge_disjoint_ids() {
        let schema = crate::Schema::new(vec![FieldType::Value, FieldType::StringRef]);

        let base_data = build_dbc(
            &[(1, "alpha"), (2, "beta")],
            &[FieldType::Value, FieldType::StringRef],
        );
        let patch_data = build_dbc(
            &[(3, "gamma"), (4, "delta")],
            &[FieldType::Value, FieldType::StringRef],
        );

        let base = DbcFile::read(&base_data).unwrap();
        let patch = DbcFile::read(&patch_data).unwrap();
        let merged = base.merge(&patch, &schema).unwrap();

        assert_eq!(merged.record_count(), 4);
        let ids: Vec<u32> = merged.records().iter().map(|r| r.id()).collect();
        assert_eq!(ids, vec![1, 2, 3, 4]);
    }

    #[test]
    fn merge_overlapping_ids() {
        let schema = crate::Schema::new(vec![FieldType::Value, FieldType::StringRef]);

        let base_data = build_dbc(
            &[(1, "old_name"), (2, "beta")],
            &[FieldType::Value, FieldType::StringRef],
        );
        let patch_data = build_dbc(
            &[(1, "new_name")],
            &[FieldType::Value, FieldType::StringRef],
        );

        let base = DbcFile::read(&base_data).unwrap();
        let patch = DbcFile::read(&patch_data).unwrap();
        let merged = base.merge(&patch, &schema).unwrap();

        assert_eq!(merged.record_count(), 2);

        let record_1 = merged.records().iter().find(|r| r.id() == 1).unwrap();
        let name = merged.string(record_1.get(1).unwrap()).unwrap();
        assert_eq!(name, "new_name");
    }

    #[test]
    fn merge_string_remapping() {
        let schema = crate::Schema::new(vec![FieldType::Value, FieldType::StringRef]);

        let base_data = build_dbc(&[(1, "shared")], &[FieldType::Value, FieldType::StringRef]);
        let patch_data = build_dbc(&[(2, "shared")], &[FieldType::Value, FieldType::StringRef]);

        let base = DbcFile::read(&base_data).unwrap();
        let patch = DbcFile::read(&patch_data).unwrap();
        let merged = base.merge(&patch, &schema).unwrap();

        let r1 = merged.records().iter().find(|r| r.id() == 1).unwrap();
        let r2 = merged.records().iter().find(|r| r.id() == 2).unwrap();

        // Both should resolve to the same string
        assert_eq!(merged.string(r1.get(1).unwrap()).unwrap(), "shared");
        assert_eq!(merged.string(r2.get(1).unwrap()).unwrap(), "shared");

        // Dedup: they should point to the same offset
        assert_eq!(r1.get(1).unwrap(), r2.get(1).unwrap());
    }

    #[test]
    fn merge_schema_mismatch() {
        let schema = crate::Schema::new(vec![FieldType::Value; 5]);

        let base_data = build_dbc(&[(1, "a")], &[FieldType::Value, FieldType::StringRef]);

        let base = DbcFile::read(&base_data).unwrap();
        let err = base.merge(&base, &schema).unwrap_err();
        assert!(matches!(err, DbcError::SchemaMismatch { .. }));
    }

    #[test]
    fn merge_field_count_mismatch() {
        let schema = crate::Schema::new(vec![FieldType::Value, FieldType::StringRef]);

        let base_data = build_dbc(&[(1, "a")], &[FieldType::Value, FieldType::StringRef]);
        let patch_data = build_dbc(
            &[(2, "b")],
            &[FieldType::Value, FieldType::StringRef, FieldType::Value],
        );

        let base = DbcFile::read(&base_data).unwrap();
        let patch = DbcFile::read(&patch_data).unwrap();
        let err = base.merge(&patch, &schema).unwrap_err();
        assert!(matches!(err, DbcError::FieldCountMismatch { .. }));
    }
}
