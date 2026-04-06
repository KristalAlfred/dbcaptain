use dbc_core::{DbcFile, DbcHeader, FieldType, Schema, StringBlockBuilder};

/// Build a synthetic DBC file as raw bytes.
fn build_fixture(records: &[Vec<u32>], field_count: u32, string_block_data: &[u8]) -> Vec<u8> {
    let record_size = field_count * 4;
    let header = DbcHeader {
        record_count: records.len() as u32,
        field_count,
        record_size,
        string_block_size: string_block_data.len() as u32,
    };

    let mut out = header.write();
    for record in records {
        for &field in record {
            out.extend_from_slice(&field.to_le_bytes());
        }
    }
    out.extend_from_slice(string_block_data);
    out
}

/// Build a DBC with string fields using a StringBlockBuilder for convenience.
fn build_dbc_with_strings(entries: &[(u32, &str, u32)], schema: &Schema) -> Vec<u8> {
    let field_count = schema.field_count();
    let string_ref_indices: Vec<usize> = schema.string_ref_indices().collect();
    let mut builder = StringBlockBuilder::new();

    let mut records = Vec::new();
    for &(id, name, extra) in entries {
        let name_offset = builder.insert(name);
        let mut fields = vec![0u32; field_count];
        fields[0] = id;
        if let Some(&idx) = string_ref_indices.first() {
            fields[idx] = name_offset;
        }
        // Put extra value in the last field if there's room
        if field_count > 2 {
            fields[field_count - 1] = extra;
        }
        records.push(fields);
    }

    let string_block = builder.finish();
    build_fixture(&records, field_count as u32, string_block.data())
}

fn three_field_schema() -> Schema {
    Schema::new(vec![
        FieldType::Value,
        FieldType::StringRef,
        FieldType::Value,
    ])
}

#[test]
fn round_trip_byte_for_byte() {
    let schema = three_field_schema();
    let data = build_dbc_with_strings(
        &[
            (1, "Fireball", 100),
            (2, "Frostbolt", 200),
            (3, "Arcane Missiles", 300),
        ],
        &schema,
    );

    let file = DbcFile::read(&data).unwrap();
    let written = file.write();

    assert_eq!(data, written, "round-trip should produce identical bytes");
}

#[test]
fn round_trip_preserves_string_resolution() {
    let schema = three_field_schema();
    let data = build_dbc_with_strings(&[(1, "Fireball", 100), (2, "Frostbolt", 200)], &schema);

    let original = DbcFile::read(&data).unwrap();
    let written = original.write();
    let reparsed = DbcFile::read(&written).unwrap();

    for (orig, re) in original.records().iter().zip(reparsed.records()) {
        assert_eq!(orig.id(), re.id());
        let orig_name = original.string(orig.get(1).unwrap()).unwrap();
        let re_name = reparsed.string(re.get(1).unwrap()).unwrap();
        assert_eq!(orig_name, re_name);
    }
}

#[test]
fn empty_file_round_trip() {
    let schema = three_field_schema();
    let data = build_dbc_with_strings(&[], &schema);

    let file = DbcFile::read(&data).unwrap();
    assert_eq!(file.record_count(), 0);

    let written = file.write();
    assert_eq!(data, written);

    let reparsed = DbcFile::read(&written).unwrap();
    assert_eq!(reparsed.record_count(), 0);
}

#[test]
fn merge_no_overlap() {
    let schema = three_field_schema();
    let base_data = build_dbc_with_strings(&[(1, "Fireball", 100), (2, "Frostbolt", 200)], &schema);
    let patch_data = build_dbc_with_strings(
        &[(3, "Arcane Missiles", 300), (4, "Pyroblast", 400)],
        &schema,
    );

    let base = DbcFile::read(&base_data).unwrap();
    let patch = DbcFile::read(&patch_data).unwrap();
    let merged = base.merge(&patch, &schema).unwrap();

    assert_eq!(merged.record_count(), 4);

    let ids: Vec<u32> = merged.records().iter().map(|r| r.id()).collect();
    assert_eq!(ids, vec![1, 2, 3, 4]);

    assert_eq!(
        merged.string(merged.records()[0].get(1).unwrap()).unwrap(),
        "Fireball"
    );
    assert_eq!(
        merged.string(merged.records()[3].get(1).unwrap()).unwrap(),
        "Pyroblast"
    );
}

#[test]
fn merge_overlap_patch_wins() {
    let schema = three_field_schema();
    let base_data = build_dbc_with_strings(&[(1, "Old Name", 100), (2, "Frostbolt", 200)], &schema);
    let patch_data = build_dbc_with_strings(&[(1, "New Name", 999)], &schema);

    let base = DbcFile::read(&base_data).unwrap();
    let patch = DbcFile::read(&patch_data).unwrap();
    let merged = base.merge(&patch, &schema).unwrap();

    assert_eq!(merged.record_count(), 2);

    let r1 = merged.records().iter().find(|r| r.id() == 1).unwrap();
    assert_eq!(merged.string(r1.get(1).unwrap()).unwrap(), "New Name");
    assert_eq!(r1.get(2).unwrap(), 999);

    let r2 = merged.records().iter().find(|r| r.id() == 2).unwrap();
    assert_eq!(merged.string(r2.get(1).unwrap()).unwrap(), "Frostbolt");
}

#[test]
fn merge_string_dedup_across_files() {
    let schema = three_field_schema();
    let base_data = build_dbc_with_strings(&[(1, "SharedName", 100)], &schema);
    let patch_data = build_dbc_with_strings(&[(2, "SharedName", 200)], &schema);

    let base = DbcFile::read(&base_data).unwrap();
    let patch = DbcFile::read(&patch_data).unwrap();
    let merged = base.merge(&patch, &schema).unwrap();

    let r1 = merged.records().iter().find(|r| r.id() == 1).unwrap();
    let r2 = merged.records().iter().find(|r| r.id() == 2).unwrap();

    assert_eq!(merged.string(r1.get(1).unwrap()).unwrap(), "SharedName");
    assert_eq!(merged.string(r2.get(1).unwrap()).unwrap(), "SharedName");

    // Dedup: same offset
    assert_eq!(r1.get(1).unwrap(), r2.get(1).unwrap());
}

#[test]
fn merge_rejects_schema_mismatch() {
    let wrong_schema = Schema::new(vec![FieldType::Value; 5]);
    let schema = three_field_schema();
    let data = build_dbc_with_strings(&[(1, "test", 0)], &schema);

    let file = DbcFile::read(&data).unwrap();
    let err = file.merge(&file, &wrong_schema).unwrap_err();
    assert!(matches!(err, dbc_core::DbcError::SchemaMismatch { .. }));
}

#[test]
fn merge_rejects_field_count_mismatch() {
    let schema_3 = three_field_schema();

    let base_data = build_dbc_with_strings(&[(1, "a", 0)], &schema_3);

    let mut builder = StringBlockBuilder::new();
    let off = builder.insert("b");
    let sb = builder.finish();
    let two_field_data = build_fixture(&[vec![2, off]], 2, sb.data());

    let base = DbcFile::read(&base_data).unwrap();
    let patch = DbcFile::read(&two_field_data).unwrap();
    let err = base.merge(&patch, &schema_3).unwrap_err();
    assert!(matches!(err, dbc_core::DbcError::FieldCountMismatch { .. }));
}

#[test]
fn merged_file_round_trips() {
    let schema = three_field_schema();
    let base_data = build_dbc_with_strings(&[(1, "Fireball", 100), (3, "Frostbolt", 300)], &schema);
    let patch_data =
        build_dbc_with_strings(&[(2, "Arcane Blast", 200), (3, "Ice Lance", 350)], &schema);

    let base = DbcFile::read(&base_data).unwrap();
    let patch = DbcFile::read(&patch_data).unwrap();
    let merged = base.merge(&patch, &schema).unwrap();

    let written = merged.write();
    let reparsed = DbcFile::read(&written).unwrap();

    assert_eq!(reparsed.record_count(), 3);
    for (m, r) in merged.records().iter().zip(reparsed.records()) {
        assert_eq!(m.id(), r.id());
        assert_eq!(m.fields(), r.fields());
    }
}

#[test]
fn binary_fixture_round_trip() {
    // Build a fixture programmatically representing a small "SpellCastTimes"-like DBC
    // Schema: ID (Value), CastTime (Value), Name (StringRef), Flags (Value)
    let _schema = Schema::new(vec![
        FieldType::Value,     // ID
        FieldType::Value,     // CastTime (ms)
        FieldType::StringRef, // Name
        FieldType::Value,     // Flags
    ]);

    let mut builder = StringBlockBuilder::new();
    let off_instant = builder.insert("Instant");
    let off_1500ms = builder.insert("1500ms");
    let off_3000ms = builder.insert("3000ms");
    let string_block = builder.finish();

    let records = vec![
        vec![1, 0, off_instant, 0],
        vec![2, 1500, off_1500ms, 1],
        vec![3, 3000, off_3000ms, 0],
    ];

    let data = build_fixture(&records, 4, string_block.data());

    // Write fixture to disk
    let fixture_path = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/cast_times.dbc");
    std::fs::write(fixture_path, &data).unwrap();

    // Read back and verify
    let file_data = std::fs::read(fixture_path).unwrap();
    let file = DbcFile::read(&file_data).unwrap();

    assert_eq!(file.record_count(), 3);
    assert_eq!(file.field_count(), 4);

    assert_eq!(file.records()[0].id(), 1);
    assert_eq!(
        file.string(file.records()[0].get(2).unwrap()).unwrap(),
        "Instant"
    );
    assert_eq!(file.records()[0].get(1).unwrap(), 0);

    assert_eq!(file.records()[1].id(), 2);
    assert_eq!(
        file.string(file.records()[1].get(2).unwrap()).unwrap(),
        "1500ms"
    );
    assert_eq!(file.records()[1].get(1).unwrap(), 1500);

    assert_eq!(file.records()[2].id(), 3);
    assert_eq!(
        file.string(file.records()[2].get(2).unwrap()).unwrap(),
        "3000ms"
    );
    assert_eq!(file.records()[2].get(3).unwrap(), 0);

    // Byte-for-byte round-trip
    let written = file.write();
    assert_eq!(file_data, written);
}

#[test]
fn read_real_file() {
    let fixture_path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/fixtures/SkillRaceClassInfo.dbc"
    );

    let file_raw = std::fs::read(fixture_path).unwrap();

    // Just make sure we can read a real file.
    let file = DbcFile::read(&file_raw).unwrap();

    assert_eq!(file.record_count(), 241)
}
