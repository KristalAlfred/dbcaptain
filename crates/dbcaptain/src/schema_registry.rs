use anyhow::Result;
use dbc_schema::RichSchema;
use include_dir::{include_dir, Dir};

static SCHEMAS_DIR: Dir = include_dir!("$CARGO_MANIFEST_DIR/../../schemas");

pub struct SchemaRegistry;

impl SchemaRegistry {
    pub fn new() -> Self {
        Self
    }

    /// Look up a schema by table name (e.g. "Spell", "SpellDuration").
    pub fn get(&self, name: &str) -> Result<RichSchema> {
        let filename = format!("{name}.toml");
        let file = SCHEMAS_DIR
            .get_file(&filename)
            .ok_or_else(|| anyhow::anyhow!("unknown schema '{name}'"))?;

        let content = file
            .contents_utf8()
            .ok_or_else(|| anyhow::anyhow!("schema file '{filename}' is not valid UTF-8"))?;

        dbc_schema::load_from_str(content)
            .map_err(|e| anyhow::anyhow!("failed to parse schema '{name}': {e}"))
    }

    /// List all available schema names.
    pub fn list(&self) -> Vec<String> {
        let mut names: Vec<String> = SCHEMAS_DIR
            .files()
            .filter_map(|f| {
                let name = f.path().file_stem()?.to_str()?;
                Some(name.to_string())
            })
            .collect();
        names.sort();
        names
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn get_known_schema() {
        let registry = SchemaRegistry::new();
        let schema = registry.get("SpellDuration").unwrap();
        assert_eq!(schema.table.name, "SpellDuration");
        assert_eq!(schema.fields.len(), 4);
    }

    #[test]
    fn get_unknown_returns_error() {
        let registry = SchemaRegistry::new();
        let result = registry.get("NonExistent");
        assert!(result.is_err());
    }

    #[test]
    fn list_returns_all_schemas() {
        let registry = SchemaRegistry::new();
        let schemas = registry.list();
        assert!(schemas.len() >= 5);
        assert!(schemas.contains(&"Spell".to_string()));
        assert!(schemas.contains(&"SpellDuration".to_string()));
        assert!(schemas.contains(&"SpellCastTimes".to_string()));
        assert!(schemas.contains(&"SpellRadius".to_string()));
        assert!(schemas.contains(&"SpellRange".to_string()));
    }
}
