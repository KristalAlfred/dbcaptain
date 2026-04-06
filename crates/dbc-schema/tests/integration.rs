use std::path::Path;

use dbc_schema::{load_from_path, lower};
use pretty_assertions::assert_eq;

fn schema_path(name: &str) -> std::path::PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../schemas")
        .join(name)
}

#[test]
fn spell_toml_234_columns() {
    let rich = load_from_path(&schema_path("Spell.toml")).unwrap();
    assert_eq!(rich.fields.len(), 170);

    let core = lower(&rich);
    assert_eq!(core.field_count(), 234);
}

#[test]
fn spell_range_toml_40_columns() {
    let rich = load_from_path(&schema_path("SpellRange.toml")).unwrap();
    assert_eq!(rich.fields.len(), 8);

    let core = lower(&rich);
    assert_eq!(core.field_count(), 40);
}

#[test]
fn spell_duration_toml_4_columns() {
    let rich = load_from_path(&schema_path("SpellDuration.toml")).unwrap();
    let core = lower(&rich);
    assert_eq!(core.field_count(), 4);
}

#[test]
fn spell_cast_times_toml_4_columns() {
    let rich = load_from_path(&schema_path("SpellCastTimes.toml")).unwrap();
    let core = lower(&rich);
    assert_eq!(core.field_count(), 4);
}

#[test]
fn spell_radius_toml_4_columns() {
    let rich = load_from_path(&schema_path("SpellRadius.toml")).unwrap();
    let core = lower(&rich);
    assert_eq!(core.field_count(), 4);
}

#[test]
fn all_schemas_load_without_error() {
    let names = [
        "Spell.toml",
        "SpellCastTimes.toml",
        "SpellDuration.toml",
        "SpellRadius.toml",
        "SpellRange.toml",
    ];
    for name in names {
        load_from_path(&schema_path(name)).unwrap_or_else(|e| panic!("failed to load {name}: {e}"));
    }
}
