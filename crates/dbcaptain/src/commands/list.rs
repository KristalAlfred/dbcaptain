use anyhow::Result;

use crate::schema_registry::SchemaRegistry;

pub fn run() -> Result<()> {
    let registry = SchemaRegistry::new();
    for name in registry.list() {
        println!("{name}");
    }
    Ok(())
}
