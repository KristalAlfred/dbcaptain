use thiserror::Error;

pub type Result<T> = std::result::Result<T, SchemaError>;

#[derive(Debug, Error)]
pub enum SchemaError {
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),

    #[error("TOML parse error: {0}")]
    Parse(#[from] toml::de::Error),

    #[error("unknown field type `{kind}` on field `{name}`")]
    InvalidFieldType { name: String, kind: String },

    #[error("invalid locale count {count} on field `{name}` (must be 9 or 16)")]
    InvalidLocaleCount { name: String, count: u8 },

    #[error("record size mismatch: expected {expected}, got {actual}")]
    RecordSizeMismatch { expected: u32, actual: u32 },

    #[error("schema has no fields")]
    EmptySchema,
}
