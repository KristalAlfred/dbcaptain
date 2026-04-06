# dbcaptain

A Rust CLI for reading, writing, creating, and merging WoW 3.3.5a DBC files.
Made to be scriptable, potentially used by LLMs if you're into that!

> Disclaimer: This has been written in large parts using LLMs! This is a project
> that I've used personally to let coding agents to help out with WoW (Wotlk) modding
> on my non-windows machines.
>
> As such, the schemas _may_ not be entirely correct (I have only tried the ones
> that I've personally been needing). If you run into an issue with a schema, first
> check that the schema is correct.

## Install

```
cargo install --path crates/dbcaptain
```

Or build from source:

```
cargo build --release
# binary at target/release/dbcaptain
```

## Commands

### read

Dump records with human-readable field names.

```
dbcaptain read Spell.dbc --schema Spell
dbcaptain read Spell.dbc --schema Spell --id 133
dbcaptain read Spell.dbc --schema Spell --search "Fireball"
dbcaptain read Spell.dbc --schema Spell --format json
```

Formats: `table` (default), `json`, `toml`, `csv`. Single-record lookups (`--id`)
render in a vertical field/value layout.

### create

Create a new DBC from a TOML file with `[[entries]]`.

```
dbcaptain create entries.toml output.dbc --schema Spell
```

### merge

Merge two DBC files. Patch records override base on ID conflict; new IDs are
appended. String block is rebuilt and deduplicated.

```
dbcaptain merge base/Spell.dbc patch.dbc merged/Spell.dbc --schema Spell
```

### apply

Apply a multi-table bundle TOML — creates and optionally merges across multiple
tables in one step.

```
dbcaptain apply bundle.toml --base-dir dbc/ --output-dir out/
```

### export

Bulk export to JSON or CSV.

```
dbcaptain export Spell.dbc --schema Spell --format json
```

### copy-entry

Extract a single record as a create-compatible TOML file.

```
dbcaptain copy-entry Spell.dbc --schema Spell --id 133
dbcaptain copy-entry Spell.dbc --schema Spell --id 133 -o fireball.toml
```

### diff

Show added, removed, and changed records between two DBC files.

```
dbcaptain diff a.dbc b.dbc --schema Spell
```

### validate

Check a DBC file against its schema (field count, string ref validity, etc.).

```
dbcaptain validate Spell.dbc --schema Spell
```

### schema

Print field definitions for a schema.

```
dbcaptain schema Spell
```

## Architecture

A Cargo workspace with three crates:

```
crates/
  dbc-core/       Schema-agnostic binary DBC read/write/merge
  dbc-schema/     TOML schema definitions, field types, lowering to dbc-core
  dbcaptain/      CLI binary — commands, formatting, schema registry
schemas/          TOML schema files (embedded at compile time)
```

**dbc-core** handles the raw binary format: header parsing, fixed-size u32 records,
string block management, and merge with string offset remapping. No schema knowledge
at this layer.

**dbc-schema** defines `RichSchema` — typed field definitions (uint32, int32, float32,
string_ref, flags, bool32, locale_string, enum) with optional descriptions and
enum/flag mappings. Schemas are authored in TOML and lowered to `dbc_core::Schema`
for validation and merge.

**dbcaptain** is the CLI. Schemas are embedded via `include_dir!` and looked up by
table name at runtime.

## Schemas

244 table schemas ship with the binary, covering all WoW 3.3.5a DBC tables.

Schema format example:

```toml
[table]
name = "SpellDuration"
build = "3.3.5a"
record_size = 16

[[fields]]
name = "ID"
type = "uint32"
description = "Primary key"

[[fields]]
name = "BaseDuration"
type = "uint32"
description = "Duration in milliseconds"
```

Supported field types: `uint32`, `int32`, `float32`, `string_ref`, `flags`,
`bool32`, `locale_string`, `enum`.

## Example workflow

```
# Inspect the schema to know what fields to fill in
dbcaptain schema Spell

# Create a patch DBC from a TOML definition
dbcaptain create my_spell.toml patch.dbc --schema Spell

# Merge with the base client DBC
dbcaptain merge Spell.dbc patch.dbc merged/Spell.dbc --schema Spell

# Pack into an MPQ and you're done
# Tip: kristalalfred/mpaqer
```

## Testing

```
cargo test --workspace
```

## License

MIT — see [LICENSE](LICENSE) for details.
