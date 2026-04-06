use std::collections::BTreeMap;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RichSchema {
    pub table: TableMeta,
    pub fields: Vec<RichField>,
    pub enums: BTreeMap<String, EnumDef>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TableMeta {
    pub name: String,
    pub build: String,
    pub record_size: Option<u32>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RichField {
    pub name: String,
    pub kind: FieldKind,
    pub description: Option<String>,
    pub enum_ref: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FieldKind {
    Uint32,
    Int32,
    Float32,
    StringRef,
    Flags,
    Bool32,
    LocaleString { locales: u8 },
    Enum,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EnumDef {
    pub values: BTreeMap<u32, String>,
}

impl EnumDef {
    /// Look up a key by its label name.
    pub fn key_by_name(&self, name: &str) -> Option<u32> {
        self.values
            .iter()
            .find(|(_, label)| label.as_str() == name)
            .map(|(key, _)| *key)
    }
}

impl FieldKind {
    /// Number of DBC columns this field expands to.
    pub fn column_count(self) -> usize {
        match self {
            FieldKind::LocaleString { .. } => 17,
            _ => 1,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn key_by_name_finds_existing() {
        let def = EnumDef {
            values: BTreeMap::from([
                (0, "Physical".to_string()),
                (1, "Holy".to_string()),
                (4, "Frost".to_string()),
            ]),
        };
        assert_eq!(def.key_by_name("Holy"), Some(1));
        assert_eq!(def.key_by_name("Frost"), Some(4));
    }

    #[test]
    fn key_by_name_returns_none_for_unknown() {
        let def = EnumDef {
            values: BTreeMap::from([(0, "Physical".to_string())]),
        };
        assert_eq!(def.key_by_name("Arcane"), None);
    }
}

impl RichSchema {
    /// Total expanded DBC column count.
    pub fn field_count(&self) -> usize {
        self.fields.iter().map(|f| f.kind.column_count()).sum()
    }

    /// Expanded column names (e.g. `SpellName_0`..`SpellName_8`, `SpellName_Flags_0`..`SpellName_Flags_7`).
    pub fn field_names(&self) -> Vec<String> {
        let mut names = Vec::with_capacity(self.field_count());
        for field in &self.fields {
            match field.kind {
                FieldKind::LocaleString { locales } => {
                    for i in 0..locales {
                        names.push(format!("{}_{}", field.name, i));
                    }
                    let flag_count = 17 - locales as usize;
                    for i in 0..flag_count {
                        names.push(format!("{}_Flags_{}", field.name, i));
                    }
                }
                _ => names.push(field.name.clone()),
            }
        }
        names
    }
}
