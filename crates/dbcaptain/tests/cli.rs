use assert_cmd::Command;
use dbc_core::{DbcFile, DbcHeader, Record, StringBlockBuilder};
use predicates::prelude::*;
use tempfile::TempDir;

fn cmd() -> Command {
    Command::cargo_bin("dbcaptain").unwrap()
}

/// Build a minimal SpellDuration DBC (4 fields: ID, BaseDuration, PerLevel, MaxDuration).
fn build_spell_duration_dbc(records: &[(u32, u32, i32, i32)]) -> Vec<u8> {
    let field_count = 4u32;
    let dbc_records: Vec<Record> = records
        .iter()
        .map(|(id, base, per_level, max)| {
            Record::new(vec![*id, *base, *per_level as u32, *max as u32])
        })
        .collect();

    let string_block = StringBlockBuilder::new().finish();
    let header = DbcHeader {
        record_count: dbc_records.len() as u32,
        field_count,
        record_size: field_count * 4,
        string_block_size: string_block.data().len() as u32,
    };

    DbcFile::from_parts(header, dbc_records, string_block).write()
}

/// Build a SpellRadius DBC (4 fields: ID, Radius, RadiusPerLevel, MaxRadius — all f32 except ID).
fn build_spell_radius_dbc(records: &[(u32, f32, f32, f32)]) -> Vec<u8> {
    let field_count = 4u32;
    let dbc_records: Vec<Record> = records
        .iter()
        .map(|(id, r, rpl, max)| Record::new(vec![*id, r.to_bits(), rpl.to_bits(), max.to_bits()]))
        .collect();

    let string_block = StringBlockBuilder::new().finish();
    let header = DbcHeader {
        record_count: dbc_records.len() as u32,
        field_count,
        record_size: field_count * 4,
        string_block_size: string_block.data().len() as u32,
    };

    DbcFile::from_parts(header, dbc_records, string_block).write()
}

#[test]
fn help_shows_all_subcommands() {
    cmd()
        .arg("--help")
        .assert()
        .success()
        .stdout(predicate::str::contains("read"))
        .stdout(predicate::str::contains("create"))
        .stdout(predicate::str::contains("merge"))
        .stdout(predicate::str::contains("export"))
        .stdout(predicate::str::contains("schema"))
        .stdout(predicate::str::contains("diff"))
        .stdout(predicate::str::contains("validate"))
        .stdout(predicate::str::contains("copy-entry"))
        .stdout(predicate::str::contains("apply"));
}

#[test]
fn schema_command_spell_duration() {
    cmd()
        .args(["schema", "SpellDuration"])
        .assert()
        .success()
        .stdout(predicate::str::contains("SpellDuration"))
        .stdout(predicate::str::contains("BaseDuration"))
        .stdout(predicate::str::contains("PerLevel"))
        .stdout(predicate::str::contains("MaximumDuration"));
}

#[test]
fn schema_command_unknown() {
    cmd()
        .args(["schema", "NonExistent"])
        .assert()
        .failure()
        .stderr(predicate::str::contains("unknown schema"));
}

#[test]
fn validate_valid_dbc() {
    let tmp = TempDir::new().unwrap();
    let dbc_path = tmp.path().join("test.dbc");
    let data = build_spell_duration_dbc(&[(1, 5000, -100, 30000), (2, 10000, 0, 60000)]);
    std::fs::write(&dbc_path, data).unwrap();

    cmd()
        .args([
            "validate",
            dbc_path.to_str().unwrap(),
            "--schema",
            "SpellDuration",
        ])
        .assert()
        .success()
        .stdout(predicate::str::contains("valid: 2 records, 4 fields"));
}

#[test]
fn validate_schema_mismatch() {
    let tmp = TempDir::new().unwrap();
    let dbc_path = tmp.path().join("test.dbc");
    // SpellDuration has 4 fields, SpellRadius also has 4 fields, but let's make a DBC with wrong field count
    let data = build_spell_duration_dbc(&[(1, 5000, -100, 30000)]);
    std::fs::write(&dbc_path, data).unwrap();

    // Spell has 234 fields, so this will mismatch
    cmd()
        .args(["validate", dbc_path.to_str().unwrap(), "--schema", "Spell"])
        .assert()
        .failure()
        .stderr(predicate::str::contains("schema does not match"));
}

#[test]
fn read_table_format() {
    let tmp = TempDir::new().unwrap();
    let dbc_path = tmp.path().join("test.dbc");
    let data = build_spell_duration_dbc(&[(1, 5000, -100, 30000)]);
    std::fs::write(&dbc_path, data).unwrap();

    cmd()
        .args([
            "read",
            dbc_path.to_str().unwrap(),
            "--schema",
            "SpellDuration",
        ])
        .assert()
        .success()
        .stdout(predicate::str::contains("ID"))
        .stdout(predicate::str::contains("BaseDuration"))
        .stdout(predicate::str::contains("5000"));
}

#[test]
fn read_json_format() {
    let tmp = TempDir::new().unwrap();
    let dbc_path = tmp.path().join("test.dbc");
    let data = build_spell_duration_dbc(&[(1, 5000, -100, 30000)]);
    std::fs::write(&dbc_path, data).unwrap();

    let output = cmd()
        .args([
            "read",
            dbc_path.to_str().unwrap(),
            "--schema",
            "SpellDuration",
            "--format",
            "json",
        ])
        .output()
        .unwrap();

    assert!(output.status.success());
    let json: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    let arr = json.as_array().unwrap();
    assert_eq!(arr.len(), 1);
    assert_eq!(arr[0]["ID"], 1);
    assert_eq!(arr[0]["BaseDuration"], 5000);
    assert_eq!(arr[0]["PerLevel"], -100);
}

#[test]
fn read_with_id_filter() {
    let tmp = TempDir::new().unwrap();
    let dbc_path = tmp.path().join("test.dbc");
    let data = build_spell_duration_dbc(&[(1, 5000, -100, 30000), (2, 10000, 0, 60000)]);
    std::fs::write(&dbc_path, data).unwrap();

    let output = cmd()
        .args([
            "read",
            dbc_path.to_str().unwrap(),
            "--schema",
            "SpellDuration",
            "--format",
            "json",
            "--id",
            "2",
        ])
        .output()
        .unwrap();

    assert!(output.status.success());
    let json: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    let arr = json.as_array().unwrap();
    assert_eq!(arr.len(), 1);
    assert_eq!(arr[0]["ID"], 2);
}

#[test]
fn read_nonexistent_id() {
    let tmp = TempDir::new().unwrap();
    let dbc_path = tmp.path().join("test.dbc");
    let data = build_spell_duration_dbc(&[(1, 5000, -100, 30000)]);
    std::fs::write(&dbc_path, data).unwrap();

    cmd()
        .args([
            "read",
            dbc_path.to_str().unwrap(),
            "--schema",
            "SpellDuration",
            "--id",
            "999",
        ])
        .assert()
        .failure()
        .stderr(predicate::str::contains("no record with ID 999"));
}

#[test]
fn export_json() {
    let tmp = TempDir::new().unwrap();
    let dbc_path = tmp.path().join("test.dbc");
    let data = build_spell_duration_dbc(&[(1, 5000, -100, 30000)]);
    std::fs::write(&dbc_path, data).unwrap();

    let output = cmd()
        .args([
            "export",
            dbc_path.to_str().unwrap(),
            "--schema",
            "SpellDuration",
            "--format",
            "json",
        ])
        .output()
        .unwrap();

    assert!(output.status.success());
    let json: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert!(json.is_array());
}

#[test]
fn export_csv() {
    let tmp = TempDir::new().unwrap();
    let dbc_path = tmp.path().join("test.dbc");
    let data = build_spell_duration_dbc(&[(1, 5000, -100, 30000), (2, 10000, 0, 60000)]);
    std::fs::write(&dbc_path, data).unwrap();

    let output = cmd()
        .args([
            "export",
            dbc_path.to_str().unwrap(),
            "--schema",
            "SpellDuration",
            "--format",
            "csv",
        ])
        .output()
        .unwrap();

    assert!(output.status.success());
    let stdout = String::from_utf8(output.stdout).unwrap();
    let lines: Vec<&str> = stdout.lines().collect();
    assert_eq!(lines.len(), 3); // header + 2 records
    assert!(lines[0].contains("ID"));
}

#[test]
fn merge_two_dbcs() {
    let tmp = TempDir::new().unwrap();
    let base_path = tmp.path().join("base.dbc");
    let patch_path = tmp.path().join("patch.dbc");
    let output_path = tmp.path().join("merged.dbc");

    let base = build_spell_duration_dbc(&[(1, 5000, -100, 30000), (2, 10000, 0, 60000)]);
    let patch = build_spell_duration_dbc(&[(2, 20000, 50, 120000), (3, 3000, 0, 10000)]);

    std::fs::write(&base_path, base).unwrap();
    std::fs::write(&patch_path, patch).unwrap();

    cmd()
        .args([
            "merge",
            base_path.to_str().unwrap(),
            patch_path.to_str().unwrap(),
            output_path.to_str().unwrap(),
            "--schema",
            "SpellDuration",
        ])
        .assert()
        .success()
        .stderr(predicate::str::contains("merged 3 records"));

    // Read back and verify
    let merged_data = std::fs::read(&output_path).unwrap();
    let merged = DbcFile::read(&merged_data).unwrap();
    assert_eq!(merged.record_count(), 3);
}

#[test]
fn diff_identical_files() {
    let tmp = TempDir::new().unwrap();
    let a_path = tmp.path().join("a.dbc");
    let b_path = tmp.path().join("b.dbc");

    let data = build_spell_duration_dbc(&[(1, 5000, -100, 30000)]);
    std::fs::write(&a_path, &data).unwrap();
    std::fs::write(&b_path, &data).unwrap();

    cmd()
        .args([
            "diff",
            a_path.to_str().unwrap(),
            b_path.to_str().unwrap(),
            "--schema",
            "SpellDuration",
        ])
        .assert()
        .success()
        .stdout(predicate::str::contains("no differences"));
}

#[test]
fn diff_shows_changes() {
    let tmp = TempDir::new().unwrap();
    let a_path = tmp.path().join("a.dbc");
    let b_path = tmp.path().join("b.dbc");

    let a_data = build_spell_duration_dbc(&[(1, 5000, -100, 30000), (2, 10000, 0, 60000)]);
    let b_data = build_spell_duration_dbc(&[(1, 5000, -100, 30000), (3, 3000, 0, 10000)]);

    std::fs::write(&a_path, a_data).unwrap();
    std::fs::write(&b_path, b_data).unwrap();

    cmd()
        .args([
            "diff",
            a_path.to_str().unwrap(),
            b_path.to_str().unwrap(),
            "--schema",
            "SpellDuration",
        ])
        .assert()
        .success()
        .stdout(predicate::str::contains("removed ID 2"))
        .stdout(predicate::str::contains("added ID 3"));
}

#[test]
fn create_and_read_round_trip() {
    let tmp = TempDir::new().unwrap();
    let input_path = tmp.path().join("input.toml");
    let output_path = tmp.path().join("output.dbc");

    let input_toml = r#"
[[entries]]
ID = 1
BaseDuration = 5000
PerLevel = -100
MaximumDuration = 30000

[[entries]]
ID = 2
BaseDuration = 10000
PerLevel = 0
MaximumDuration = 60000
"#;
    std::fs::write(&input_path, input_toml).unwrap();

    // Create
    cmd()
        .args([
            "create",
            input_path.to_str().unwrap(),
            output_path.to_str().unwrap(),
            "--schema",
            "SpellDuration",
        ])
        .assert()
        .success()
        .stderr(predicate::str::contains("created"))
        .stderr(predicate::str::contains("2 records"));

    // Read back
    let output = cmd()
        .args([
            "read",
            output_path.to_str().unwrap(),
            "--schema",
            "SpellDuration",
            "--format",
            "json",
        ])
        .output()
        .unwrap();

    assert!(output.status.success());
    let json: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    let arr = json.as_array().unwrap();
    assert_eq!(arr.len(), 2);
    assert_eq!(arr[0]["ID"], 1);
    assert_eq!(arr[0]["BaseDuration"], 5000);
    assert_eq!(arr[0]["PerLevel"], -100);
    assert_eq!(arr[0]["MaximumDuration"], 30000);
    assert_eq!(arr[1]["ID"], 2);
}

#[test]
fn read_float_fields() {
    let tmp = TempDir::new().unwrap();
    let dbc_path = tmp.path().join("test.dbc");
    let data = build_spell_radius_dbc(&[(1, 5.0, 0.5, 30.0)]);
    std::fs::write(&dbc_path, data).unwrap();

    let output = cmd()
        .args([
            "read",
            dbc_path.to_str().unwrap(),
            "--schema",
            "SpellRadius",
            "--format",
            "json",
        ])
        .output()
        .unwrap();

    assert!(output.status.success());
    let json: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    let arr = json.as_array().unwrap();
    assert_eq!(arr[0]["ID"], 1);
    let radius = arr[0]["Radius"].as_f64().unwrap();
    assert!((radius - 5.0).abs() < 0.01);
}

#[test]
fn copy_entry_extracts_record() {
    let tmp = TempDir::new().unwrap();
    let dbc_path = tmp.path().join("test.dbc");
    let output_path = tmp.path().join("entry.toml");

    let data = build_spell_duration_dbc(&[(1, 5000, -100, 30000), (2, 10000, 0, 60000)]);
    std::fs::write(&dbc_path, data).unwrap();

    cmd()
        .args([
            "copy-entry",
            dbc_path.to_str().unwrap(),
            "--schema",
            "SpellDuration",
            "--id",
            "2",
            "-o",
            output_path.to_str().unwrap(),
        ])
        .assert()
        .success()
        .stderr(predicate::str::contains("wrote record 2"));

    let content = std::fs::read_to_string(&output_path).unwrap();
    assert!(content.contains("[[entries]]"));
    assert!(content.contains("ID = 2"));
    assert!(content.contains("BaseDuration = 10000"));
}

#[test]
fn copy_entry_round_trip() {
    let tmp = TempDir::new().unwrap();
    let dbc_path = tmp.path().join("source.dbc");
    let toml_path = tmp.path().join("copied.toml");
    let recreated_path = tmp.path().join("recreated.dbc");

    let data = build_spell_duration_dbc(&[(1, 5000, -100, 30000), (2, 10000, 0, 60000)]);
    std::fs::write(&dbc_path, data).unwrap();

    // Extract record 2
    cmd()
        .args([
            "copy-entry",
            dbc_path.to_str().unwrap(),
            "--schema",
            "SpellDuration",
            "--id",
            "2",
            "-o",
            toml_path.to_str().unwrap(),
        ])
        .assert()
        .success();

    // Create a new DBC from the extracted TOML
    cmd()
        .args([
            "create",
            toml_path.to_str().unwrap(),
            recreated_path.to_str().unwrap(),
            "--schema",
            "SpellDuration",
        ])
        .assert()
        .success();

    // Read back and verify values match
    let output = cmd()
        .args([
            "read",
            recreated_path.to_str().unwrap(),
            "--schema",
            "SpellDuration",
            "--format",
            "json",
        ])
        .output()
        .unwrap();

    assert!(output.status.success());
    let json: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    let arr = json.as_array().unwrap();
    assert_eq!(arr.len(), 1);
    assert_eq!(arr[0]["ID"], 2);
    assert_eq!(arr[0]["BaseDuration"], 10000);
    assert_eq!(arr[0]["PerLevel"], 0);
    assert_eq!(arr[0]["MaximumDuration"], 60000);
}

#[test]
fn copy_entry_float_round_trip() {
    let tmp = TempDir::new().unwrap();
    let dbc_path = tmp.path().join("source.dbc");
    let toml_path = tmp.path().join("copied.toml");
    let recreated_path = tmp.path().join("recreated.dbc");

    let data = build_spell_radius_dbc(&[(1, 5.0, 0.5, 30.0)]);
    std::fs::write(&dbc_path, data).unwrap();

    // Extract record 1
    cmd()
        .args([
            "copy-entry",
            dbc_path.to_str().unwrap(),
            "--schema",
            "SpellRadius",
            "--id",
            "1",
            "-o",
            toml_path.to_str().unwrap(),
        ])
        .assert()
        .success();

    // Create from the extracted TOML
    cmd()
        .args([
            "create",
            toml_path.to_str().unwrap(),
            recreated_path.to_str().unwrap(),
            "--schema",
            "SpellRadius",
        ])
        .assert()
        .success();

    // Read back and verify floats survived the round-trip
    let output = cmd()
        .args([
            "read",
            recreated_path.to_str().unwrap(),
            "--schema",
            "SpellRadius",
            "--format",
            "json",
        ])
        .output()
        .unwrap();

    assert!(output.status.success());
    let json: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    let arr = json.as_array().unwrap();
    assert_eq!(arr[0]["ID"], 1);
    let radius = arr[0]["Radius"].as_f64().unwrap();
    assert!((radius - 5.0).abs() < 0.01);
    let rpl = arr[0]["RadiusPerLevel"].as_f64().unwrap();
    assert!((rpl - 0.5).abs() < 0.01);
    let max = arr[0]["MaximumRadius"].as_f64().unwrap();
    assert!((max - 30.0).abs() < 0.01);
}

#[test]
fn copy_entry_nonexistent_id() {
    let tmp = TempDir::new().unwrap();
    let dbc_path = tmp.path().join("test.dbc");
    let data = build_spell_duration_dbc(&[(1, 5000, -100, 30000)]);
    std::fs::write(&dbc_path, data).unwrap();

    cmd()
        .args([
            "copy-entry",
            dbc_path.to_str().unwrap(),
            "--schema",
            "SpellDuration",
            "--id",
            "999",
        ])
        .assert()
        .failure()
        .stderr(predicate::str::contains("no record with ID 999"));
}

#[test]
fn create_item_with_enum_names() {
    let tmp = TempDir::new().unwrap();
    let input_path = tmp.path().join("input.toml");
    let output_path = tmp.path().join("output.dbc");

    let input_toml = r#"
[[entries]]
ID = 100
ClassID = "Weapon"
SubClassID = 1
SoundOverrideSubclass = -1
Material = 1
DisplayInfoID = 5000
InventoryType = "TwoHandWeapon"
SheatheType = "TwoHandedWeapon"
"#;
    std::fs::write(&input_path, input_toml).unwrap();

    cmd()
        .args([
            "create",
            input_path.to_str().unwrap(),
            output_path.to_str().unwrap(),
            "--schema",
            "Item",
        ])
        .assert()
        .success()
        .stderr(predicate::str::contains("1 records"));

    let output = cmd()
        .args([
            "read",
            output_path.to_str().unwrap(),
            "--schema",
            "Item",
            "--format",
            "json",
        ])
        .output()
        .unwrap();

    assert!(output.status.success());
    let json: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    let arr = json.as_array().unwrap();
    assert_eq!(arr.len(), 1);
    assert_eq!(arr[0]["ID"], 100);
    assert_eq!(arr[0]["ClassID"], 2); // Weapon = 2
    assert_eq!(arr[0]["InventoryType"], 17); // TwoHandWeapon = 17
    assert_eq!(arr[0]["SheatheType"], 1); // TwoHandedWeapon = 1
}

#[test]
fn create_item_display_info_with_strings() {
    let tmp = TempDir::new().unwrap();
    let input_path = tmp.path().join("input.toml");
    let output_path = tmp.path().join("output.dbc");

    let input_toml = r#"
[[entries]]
ID = 1
ModelName1 = "sword.mdx"
ModelName2 = ""
ModelTexture1 = "sword_skin.blp"
ModelTexture2 = ""
Icon1 = "INV_Sword_01"
Icon2 = ""
GeosetGroup1 = 0
GeosetGroup2 = 0
GeosetGroup3 = 0
Flags = 0
SpellVisualID = 0
GroupSoundIndex = 0
HelmetGeosetVisMale = 0
HelmetGeosetVisFemale = 0
Texture1 = ""
Texture2 = ""
Texture3 = ""
Texture4 = ""
Texture5 = ""
Texture6 = ""
Texture7 = ""
Texture8 = ""
ItemVisual = 0
ParticleColorID = 0
"#;
    std::fs::write(&input_path, input_toml).unwrap();

    cmd()
        .args([
            "create",
            input_path.to_str().unwrap(),
            output_path.to_str().unwrap(),
            "--schema",
            "ItemDisplayInfo",
        ])
        .assert()
        .success();

    let output = cmd()
        .args([
            "read",
            output_path.to_str().unwrap(),
            "--schema",
            "ItemDisplayInfo",
            "--format",
            "json",
        ])
        .output()
        .unwrap();

    assert!(output.status.success());
    let json: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    let arr = json.as_array().unwrap();
    assert_eq!(arr[0]["ID"], 1);
    assert_eq!(arr[0]["ModelName1"], "sword.mdx");
    assert_eq!(arr[0]["Icon1"], "INV_Sword_01");
    assert_eq!(arr[0]["ModelTexture1"], "sword_skin.blp");
}

#[test]
fn create_item_sub_class_class_id_zero() {
    let tmp = TempDir::new().unwrap();
    let input_path = tmp.path().join("input.toml");
    let output_path = tmp.path().join("output.dbc");

    let input_toml = r#"
[[entries]]
ClassID = 0
SubClassID = 0
PrerequisiteProficiency = 0
PostrequisiteProficiency = 0
Flags = 0
DisplayFlags = 0
WeaponParrySeq = 0
WeaponReadySeq = 0
WeaponAttackSeq = 0
WeaponSwingSize = 0
DisplayName = "Consumable"
VerboseName = "Consumable"
"#;
    std::fs::write(&input_path, input_toml).unwrap();

    // This should succeed — ClassID=0 is valid for ItemSubClass
    cmd()
        .args([
            "create",
            input_path.to_str().unwrap(),
            output_path.to_str().unwrap(),
            "--schema",
            "ItemSubClass",
        ])
        .assert()
        .success()
        .stderr(predicate::str::contains("1 records"));

    let output = cmd()
        .args([
            "read",
            output_path.to_str().unwrap(),
            "--schema",
            "ItemSubClass",
            "--format",
            "json",
        ])
        .output()
        .unwrap();

    assert!(output.status.success());
    let json: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    let arr = json.as_array().unwrap();
    assert_eq!(arr.len(), 1);
    assert_eq!(arr[0]["ClassID"], 0);
    assert_eq!(arr[0]["SubClassID"], 0);
    assert_eq!(arr[0]["DisplayName"], "Consumable");
}

#[test]
fn apply_creates_when_no_base() {
    let tmp = TempDir::new().unwrap();
    let bundle_path = tmp.path().join("bundle.toml");
    let base_dir = tmp.path().join("base");
    let output_dir = tmp.path().join("out");
    std::fs::create_dir(&base_dir).unwrap();

    let bundle = r#"
[SpellDuration]
[[SpellDuration.entries]]
ID = 90001
BaseDuration = 5000
PerLevel = 0
MaximumDuration = 5000
"#;
    std::fs::write(&bundle_path, bundle).unwrap();

    cmd()
        .args([
            "apply",
            bundle_path.to_str().unwrap(),
            "--base-dir",
            base_dir.to_str().unwrap(),
            "--output-dir",
            output_dir.to_str().unwrap(),
        ])
        .assert()
        .success()
        .stderr(predicate::str::contains("wrote SpellDuration.dbc"));

    // Read back the created file
    let output = cmd()
        .args([
            "read",
            output_dir.join("SpellDuration.dbc").to_str().unwrap(),
            "--schema",
            "SpellDuration",
            "--format",
            "json",
        ])
        .output()
        .unwrap();

    assert!(output.status.success());
    let json: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    let arr = json.as_array().unwrap();
    assert_eq!(arr.len(), 1);
    assert_eq!(arr[0]["ID"], 90001);
    assert_eq!(arr[0]["BaseDuration"], 5000);
}

#[test]
fn apply_merges_when_base_exists() {
    let tmp = TempDir::new().unwrap();
    let bundle_path = tmp.path().join("bundle.toml");
    let base_dir = tmp.path().join("base");
    let output_dir = tmp.path().join("out");
    std::fs::create_dir(&base_dir).unwrap();

    // Write a base DBC with one record
    let base_data = build_spell_duration_dbc(&[(1, 5000, -100, 30000)]);
    std::fs::write(base_dir.join("SpellDuration.dbc"), base_data).unwrap();

    let bundle = r#"
[SpellDuration]
[[SpellDuration.entries]]
ID = 2
BaseDuration = 8000
PerLevel = 0
MaximumDuration = 8000
"#;
    std::fs::write(&bundle_path, bundle).unwrap();

    cmd()
        .args([
            "apply",
            bundle_path.to_str().unwrap(),
            "--base-dir",
            base_dir.to_str().unwrap(),
            "--output-dir",
            output_dir.to_str().unwrap(),
        ])
        .assert()
        .success();

    // Merged output should have both records
    let merged_data = std::fs::read(output_dir.join("SpellDuration.dbc")).unwrap();
    let merged = DbcFile::read(&merged_data).unwrap();
    assert_eq!(merged.record_count(), 2);
}

#[test]
fn apply_unknown_schema_fails() {
    let tmp = TempDir::new().unwrap();
    let bundle_path = tmp.path().join("bundle.toml");
    let base_dir = tmp.path().join("base");
    let output_dir = tmp.path().join("out");
    std::fs::create_dir(&base_dir).unwrap();

    let bundle = r#"
[BogusTable]
[[BogusTable.entries]]
ID = 1
"#;
    std::fs::write(&bundle_path, bundle).unwrap();

    cmd()
        .args([
            "apply",
            bundle_path.to_str().unwrap(),
            "--base-dir",
            base_dir.to_str().unwrap(),
            "--output-dir",
            output_dir.to_str().unwrap(),
        ])
        .assert()
        .failure()
        .stderr(predicate::str::contains("BogusTable"));

    // No output files should be written
    assert!(!output_dir.exists());
}

#[test]
fn apply_multiple_tables() {
    let tmp = TempDir::new().unwrap();
    let bundle_path = tmp.path().join("bundle.toml");
    let base_dir = tmp.path().join("base");
    let output_dir = tmp.path().join("out");
    std::fs::create_dir(&base_dir).unwrap();

    let bundle = r#"
[SpellDuration]
[[SpellDuration.entries]]
ID = 1
BaseDuration = 5000
PerLevel = 0
MaximumDuration = 5000

[SpellRadius]
[[SpellRadius.entries]]
ID = 1
Radius = 10.0
RadiusPerLevel = 0.0
MaximumRadius = 10.0
"#;
    std::fs::write(&bundle_path, bundle).unwrap();

    cmd()
        .args([
            "apply",
            bundle_path.to_str().unwrap(),
            "--base-dir",
            base_dir.to_str().unwrap(),
            "--output-dir",
            output_dir.to_str().unwrap(),
        ])
        .assert()
        .success();

    assert!(output_dir.join("SpellDuration.dbc").exists());
    assert!(output_dir.join("SpellRadius.dbc").exists());
}

#[test]
fn apply_bundle_end_to_end() {
    let tmp = TempDir::new().unwrap();
    let bundle_path = tmp.path().join("bundle.toml");
    let base_dir = tmp.path().join("base");
    let output_dir = tmp.path().join("out");
    std::fs::create_dir(&base_dir).unwrap();

    let bundle = r#"
[SpellDuration]
[[SpellDuration.entries]]
ID = 90001
BaseDuration = 12000
PerLevel = -50
MaximumDuration = 60000

[[SpellDuration.entries]]
ID = 90002
BaseDuration = 3000
PerLevel = 0
MaximumDuration = 3000

[SpellRadius]
[[SpellRadius.entries]]
ID = 80001
Radius = 8.5
RadiusPerLevel = 0.25
MaximumRadius = 40.0

[Item]
[[Item.entries]]
ID = 70001
ClassID = "Weapon"
SubClassID = 1
SoundOverrideSubclass = -1
Material = 1
DisplayInfoID = 5000
InventoryType = "TwoHandWeapon"
SheatheType = "TwoHandedWeapon"
"#;
    std::fs::write(&bundle_path, bundle).unwrap();

    // Apply the bundle against an empty base directory
    cmd()
        .args([
            "apply",
            bundle_path.to_str().unwrap(),
            "--base-dir",
            base_dir.to_str().unwrap(),
            "--output-dir",
            output_dir.to_str().unwrap(),
        ])
        .assert()
        .success()
        .stderr(predicate::str::contains("SpellDuration.dbc"))
        .stderr(predicate::str::contains("SpellRadius.dbc"))
        .stderr(predicate::str::contains("Item.dbc"));

    // Verify SpellDuration: two records with integer fields
    let sd_out = cmd()
        .args([
            "read",
            output_dir.join("SpellDuration.dbc").to_str().unwrap(),
            "--schema",
            "SpellDuration",
            "--format",
            "json",
        ])
        .output()
        .unwrap();
    assert!(sd_out.status.success());
    let sd_json: serde_json::Value = serde_json::from_slice(&sd_out.stdout).unwrap();
    let sd = sd_json.as_array().unwrap();
    assert_eq!(sd.len(), 2);
    assert_eq!(sd[0]["ID"], 90001);
    assert_eq!(sd[0]["BaseDuration"], 12000);
    assert_eq!(sd[0]["PerLevel"], -50);
    assert_eq!(sd[0]["MaximumDuration"], 60000);
    assert_eq!(sd[1]["ID"], 90002);
    assert_eq!(sd[1]["BaseDuration"], 3000);

    // Verify SpellRadius: one record with float fields
    let sr_out = cmd()
        .args([
            "read",
            output_dir.join("SpellRadius.dbc").to_str().unwrap(),
            "--schema",
            "SpellRadius",
            "--format",
            "json",
        ])
        .output()
        .unwrap();
    assert!(sr_out.status.success());
    let sr_json: serde_json::Value = serde_json::from_slice(&sr_out.stdout).unwrap();
    let sr = sr_json.as_array().unwrap();
    assert_eq!(sr.len(), 1);
    assert_eq!(sr[0]["ID"], 80001);
    let radius = sr[0]["Radius"].as_f64().unwrap();
    assert!((radius - 8.5).abs() < 0.01);
    let rpl = sr[0]["RadiusPerLevel"].as_f64().unwrap();
    assert!((rpl - 0.25).abs() < 0.01);
    let max_r = sr[0]["MaximumRadius"].as_f64().unwrap();
    assert!((max_r - 40.0).abs() < 0.01);

    // Verify Item: one record with enum fields resolved to numeric values
    let item_out = cmd()
        .args([
            "read",
            output_dir.join("Item.dbc").to_str().unwrap(),
            "--schema",
            "Item",
            "--format",
            "json",
        ])
        .output()
        .unwrap();
    assert!(item_out.status.success());
    let item_json: serde_json::Value = serde_json::from_slice(&item_out.stdout).unwrap();
    let items = item_json.as_array().unwrap();
    assert_eq!(items.len(), 1);
    assert_eq!(items[0]["ID"], 70001);
    assert_eq!(items[0]["ClassID"], 2); // Weapon = 2
    assert_eq!(items[0]["SubClassID"], 1);
    assert_eq!(items[0]["SoundOverrideSubclass"], -1);
    assert_eq!(items[0]["DisplayInfoID"], 5000);
    assert_eq!(items[0]["InventoryType"], 17); // TwoHandWeapon = 17
    assert_eq!(items[0]["SheatheType"], 1); // TwoHandedWeapon = 1
}

#[test]
fn read_with_search_filter() {
    let tmp = TempDir::new().unwrap();
    let input_path = tmp.path().join("input.toml");
    let output_path = tmp.path().join("output.dbc");

    let input_toml = r#"
[[entries]]
ID = 1
ModelName1 = "sword.mdx"
ModelName2 = ""
ModelTexture1 = "sword_skin.blp"
ModelTexture2 = ""
Icon1 = "INV_Sword_01"
Icon2 = ""
GeosetGroup1 = 0
GeosetGroup2 = 0
GeosetGroup3 = 0
Flags = 0
SpellVisualID = 0
GroupSoundIndex = 0
HelmetGeosetVisMale = 0
HelmetGeosetVisFemale = 0
Texture1 = ""
Texture2 = ""
Texture3 = ""
Texture4 = ""
Texture5 = ""
Texture6 = ""
Texture7 = ""
Texture8 = ""
ItemVisual = 0
ParticleColorID = 0

[[entries]]
ID = 2
ModelName1 = "axe.mdx"
ModelName2 = ""
ModelTexture1 = "axe_skin.blp"
ModelTexture2 = ""
Icon1 = "INV_Axe_01"
Icon2 = ""
GeosetGroup1 = 0
GeosetGroup2 = 0
GeosetGroup3 = 0
Flags = 0
SpellVisualID = 0
GroupSoundIndex = 0
HelmetGeosetVisMale = 0
HelmetGeosetVisFemale = 0
Texture1 = ""
Texture2 = ""
Texture3 = ""
Texture4 = ""
Texture5 = ""
Texture6 = ""
Texture7 = ""
Texture8 = ""
ItemVisual = 0
ParticleColorID = 0
"#;
    std::fs::write(&input_path, input_toml).unwrap();

    cmd()
        .args([
            "create",
            input_path.to_str().unwrap(),
            output_path.to_str().unwrap(),
            "--schema",
            "ItemDisplayInfo",
        ])
        .assert()
        .success();

    let output = cmd()
        .args([
            "read",
            output_path.to_str().unwrap(),
            "--schema",
            "ItemDisplayInfo",
            "--format",
            "json",
            "--search",
            "SWORD",
        ])
        .output()
        .unwrap();

    assert!(output.status.success());
    let json: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    let arr = json.as_array().unwrap();
    assert_eq!(arr.len(), 1);
    assert_eq!(arr[0]["ID"], 1);
}

#[test]
fn copy_entry_stdout() {
    let tmp = TempDir::new().unwrap();
    let dbc_path = tmp.path().join("test.dbc");
    let data = build_spell_duration_dbc(&[(1, 5000, -100, 30000)]);
    std::fs::write(&dbc_path, data).unwrap();

    cmd()
        .args([
            "copy-entry",
            dbc_path.to_str().unwrap(),
            "--schema",
            "SpellDuration",
            "--id",
            "1",
        ])
        .assert()
        .success()
        .stdout(predicate::str::contains("[[entries]]"))
        .stdout(predicate::str::contains("ID = 1"))
        .stdout(predicate::str::contains("BaseDuration = 5000"));
}
