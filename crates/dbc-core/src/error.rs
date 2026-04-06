use thiserror::Error;

#[derive(Debug, Error)]
pub enum DbcError {
    #[error("invalid magic: expected WDBC")]
    InvalidMagic,

    #[error("unexpected end of file")]
    UnexpectedEof,

    #[error("size mismatch: expected {expected} bytes, got {actual}")]
    SizeMismatch { expected: usize, actual: usize },

    #[error("invalid record size: field_count ({field_count}) * 4 != record_size ({record_size})")]
    InvalidRecordSize { field_count: u32, record_size: u32 },

    #[error("invalid string offset: {offset} is out of bounds (block size: {block_size})")]
    InvalidStringOffset { offset: u32, block_size: usize },

    #[error("duplicate record ID: {0}")]
    DuplicateId(u32),

    #[error("schema mismatch: schema has {schema} fields, file has {file} fields")]
    SchemaMismatch { schema: usize, file: u32 },

    #[error("field count mismatch: base has {base} fields, patch has {patch} fields")]
    FieldCountMismatch { base: u32, patch: u32 },
}
