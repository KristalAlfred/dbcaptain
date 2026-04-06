use anyhow::Result;
use comfy_table::{presets::UTF8_FULL_CONDENSED, Table};

use crate::cli::OutputFormat;
use crate::interpret::InterpretedRecord;

/// Format interpreted records according to the chosen output format.
/// `vertical` switches table output to one-field-per-row layout.
pub fn format_records(
    records: &[InterpretedRecord],
    format: &OutputFormat,
    vertical: bool,
) -> Result<String> {
    match format {
        OutputFormat::Json => format_json(records),
        OutputFormat::Toml => format_toml(records),
        OutputFormat::Table => {
            if vertical && records.len() == 1 {
                format_vertical_table(&records[0])
            } else {
                format_table(records)
            }
        }
        OutputFormat::Csv => {
            let mut buf = Vec::new();
            {
                let mut writer = csv::Writer::from_writer(&mut buf);
                write_csv(records, &mut writer)?;
                writer.flush()?;
            }
            Ok(String::from_utf8(buf)?)
        }
    }
}

pub fn format_json(records: &[InterpretedRecord]) -> Result<String> {
    let json = serde_json::to_string_pretty(records)?;
    Ok(format!("{json}\n"))
}

fn format_toml(records: &[InterpretedRecord]) -> Result<String> {
    #[derive(serde::Serialize)]
    struct Wrapper<'a> {
        records: &'a [InterpretedRecord],
    }
    let wrapper = Wrapper { records };
    let s = toml::to_string_pretty(&wrapper)?;
    Ok(s)
}

fn format_table(records: &[InterpretedRecord]) -> Result<String> {
    if records.is_empty() {
        return Ok("(no records)\n".to_string());
    }

    let mut table = Table::new();
    table.load_preset(UTF8_FULL_CONDENSED);

    let headers: Vec<&str> = records[0].fields.iter().map(|(n, _)| n.as_str()).collect();
    table.set_header(&headers);

    for record in records {
        let row: Vec<String> = record.fields.iter().map(|(_, v)| v.to_string()).collect();
        table.add_row(row);
    }

    Ok(format!("{table}\n"))
}

fn format_vertical_table(record: &InterpretedRecord) -> Result<String> {
    let mut table = Table::new();
    table.load_preset(UTF8_FULL_CONDENSED);
    table.set_header(["Field", "Value"]);

    for (name, value) in &record.fields {
        table.add_row([name.as_str(), &value.to_string()]);
    }

    Ok(format!("{table}\n"))
}

pub fn write_csv<W: std::io::Write>(
    records: &[InterpretedRecord],
    writer: &mut csv::Writer<W>,
) -> Result<()> {
    if records.is_empty() {
        return Ok(());
    }

    let headers: Vec<&str> = records[0].fields.iter().map(|(n, _)| n.as_str()).collect();
    writer.write_record(&headers)?;

    for record in records {
        let row: Vec<String> = record.fields.iter().map(|(_, v)| v.to_string()).collect();
        writer.write_record(&row)?;
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::interpret::FieldValue;

    fn sample_records() -> Vec<InterpretedRecord> {
        vec![
            InterpretedRecord {
                id: 1,
                fields: vec![
                    ("ID".to_string(), FieldValue::Uint32(1)),
                    (
                        "Name".to_string(),
                        FieldValue::String("Fireball".to_string()),
                    ),
                    ("Cost".to_string(), FieldValue::Int32(100)),
                ],
            },
            InterpretedRecord {
                id: 2,
                fields: vec![
                    ("ID".to_string(), FieldValue::Uint32(2)),
                    (
                        "Name".to_string(),
                        FieldValue::String("Frostbolt".to_string()),
                    ),
                    ("Cost".to_string(), FieldValue::Int32(80)),
                ],
            },
        ]
    }

    #[test]
    fn json_output_is_valid() {
        let records = sample_records();
        let output = format_json(&records).unwrap();
        let parsed: serde_json::Value = serde_json::from_str(&output).unwrap();
        assert!(parsed.is_array());
        assert_eq!(parsed.as_array().unwrap().len(), 2);
    }

    #[test]
    fn csv_output_has_header_and_rows() {
        let records = sample_records();
        let mut buf = Vec::new();
        {
            let mut writer = csv::Writer::from_writer(&mut buf);
            write_csv(&records, &mut writer).unwrap();
            writer.flush().unwrap();
        }
        let output = String::from_utf8(buf).unwrap();
        let lines: Vec<&str> = output.lines().collect();
        assert_eq!(lines.len(), 3); // header + 2 records
        assert!(lines[0].contains("ID"));
        assert!(lines[0].contains("Name"));
    }

    #[test]
    fn table_output_contains_field_names() {
        let records = sample_records();
        let output = format_table(&records).unwrap();
        assert!(output.contains("ID"));
        assert!(output.contains("Name"));
        assert!(output.contains("Fireball"));
    }

    #[test]
    fn vertical_table_for_single_record() {
        let records = sample_records();
        let output = format_vertical_table(&records[0]).unwrap();
        assert!(output.contains("Field"));
        assert!(output.contains("Value"));
        assert!(output.contains("Fireball"));
    }
}
