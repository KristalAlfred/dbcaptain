mod error;
mod file;
mod header;
mod record;
mod schema;
mod string_block;

pub use error::DbcError;
pub use file::DbcFile;
pub use header::DbcHeader;
pub use record::Record;
pub use schema::{FieldType, Schema};
pub use string_block::{StringBlock, StringBlockBuilder};

pub type Result<T> = std::result::Result<T, DbcError>;
