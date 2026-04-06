use anyhow::Result;
use comfy_table::{presets::UTF8_FULL_CONDENSED, Table};

use dbc_schema::FieldKind;

use crate::schema_registry::SchemaRegistry;

pub fn run(name: String) -> Result<()> {
    let registry = SchemaRegistry::new();
    let schema = registry.get(&name)?;

    println!("Table: {}", schema.table.name);
    println!("Build: {}", schema.table.build);
    println!(
        "Fields: {} (logical), {} (DBC columns)",
        schema.fields.len(),
        schema.field_count()
    );
    if let Some(record_size) = schema.table.record_size {
        println!("Record size: {} bytes", record_size);
    }
    println!();

    let mut table = Table::new();
    table.load_preset(UTF8_FULL_CONDENSED);
    table.set_header(["#", "Name", "Type", "Columns", "Description"]);

    let mut col = 0;
    for (i, field) in schema.fields.iter().enumerate() {
        let col_count = field.kind.column_count();
        let col_range = if col_count == 1 {
            format!("{col}")
        } else {
            format!("{col}..{}", col + col_count - 1)
        };

        table.add_row([
            &(i + 1).to_string(),
            &field.name,
            &format_kind(field.kind),
            &col_range,
            field.description.as_deref().unwrap_or(""),
        ]);
        col += col_count;
    }
    println!("{table}");

    if !schema.enums.is_empty() {
        println!();
        for (enum_name, enum_def) in &schema.enums {
            println!("Enum: {enum_name}");
            for (value, label) in &enum_def.values {
                println!("  {value} = {label}");
            }
        }
    }

    Ok(())
}

fn format_kind(kind: FieldKind) -> String {
    match kind {
        FieldKind::Uint32 => "uint32".to_string(),
        FieldKind::Int32 => "int32".to_string(),
        FieldKind::Float32 => "float32".to_string(),
        FieldKind::StringRef => "string_ref".to_string(),
        FieldKind::Flags => "flags".to_string(),
        FieldKind::Bool32 => "bool32".to_string(),
        FieldKind::LocaleString { locales } => format!("locale_string({locales})"),
        FieldKind::Enum => "enum".to_string(),
    }
}
