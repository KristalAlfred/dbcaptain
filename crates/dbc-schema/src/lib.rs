mod error;
pub mod loader;
pub mod lower;
pub mod types;

pub use error::{Result, SchemaError};
pub use loader::{load_from_path, load_from_str};
pub use lower::lower;
pub use types::{EnumDef, FieldKind, RichField, RichSchema, TableMeta};

impl RichSchema {
    pub fn to_core_schema(&self) -> dbc_core::Schema {
        lower::lower(self)
    }
}
