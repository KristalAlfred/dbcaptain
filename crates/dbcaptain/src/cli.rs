use std::path::PathBuf;

use clap::{Parser, Subcommand, ValueEnum};

#[derive(Parser)]
#[command(name = "dbcaptain", about = "CLI tool for WoW 3.3.5a DBC files")]
pub struct Cli {
    #[command(subcommand)]
    pub command: Command,
}

#[derive(Subcommand)]
pub enum Command {
    /// Dump records with field names
    Read {
        /// Path to the DBC file
        file: PathBuf,
        /// Schema name (e.g. "Spell", "SpellDuration")
        #[arg(long)]
        schema: String,
        /// Filter by record ID
        #[arg(long)]
        id: Option<u32>,
        /// Filter by string field (case-insensitive)
        #[arg(long)]
        search: Option<String>,
        /// Output format
        #[arg(long, value_enum, default_value_t = OutputFormat::Table)]
        format: OutputFormat,
    },
    /// Create a DBC file from TOML entries
    Create {
        /// Path to input TOML file with entries
        input: PathBuf,
        /// Path to output DBC file
        output: PathBuf,
        /// Schema name
        #[arg(long)]
        schema: String,
    },
    /// Merge two DBC files (patch overrides base)
    Merge {
        /// Base DBC file
        base: PathBuf,
        /// Patch DBC file (overrides base)
        patch: PathBuf,
        /// Output DBC file
        output: PathBuf,
        /// Schema name (required for string offset remapping)
        #[arg(long)]
        schema: String,
    },
    /// Export records to JSON or CSV
    Export {
        /// Path to the DBC file
        file: PathBuf,
        /// Schema name
        #[arg(long)]
        schema: String,
        /// Output format
        #[arg(long, value_enum, default_value_t = ExportFormat::Json)]
        format: ExportFormat,
    },
    /// Print schema field definitions
    Schema {
        /// Schema name (e.g. "Spell", "SpellDuration")
        name: String,
    },
    /// Show differences between two DBC files
    Diff {
        /// First DBC file
        a: PathBuf,
        /// Second DBC file
        b: PathBuf,
        /// Schema name
        #[arg(long)]
        schema: String,
    },
    /// Validate a DBC file against its schema
    Validate {
        /// Path to the DBC file
        file: PathBuf,
        /// Schema name
        #[arg(long)]
        schema: String,
    },
    /// Apply a multi-table bundle TOML (create + optional merge per table)
    Apply {
        /// Path to bundle TOML file
        input: PathBuf,
        /// Directory containing base DBC files (merged if present)
        #[arg(long)]
        base_dir: PathBuf,
        /// Directory to write output DBC files
        #[arg(long)]
        output_dir: PathBuf,
    },
    /// List all available schema names
    List,
    /// Extract a record as a create-compatible TOML file
    CopyEntry {
        /// Path to the DBC file
        file: PathBuf,
        /// Schema name
        #[arg(long)]
        schema: String,
        /// Record ID to extract
        #[arg(long)]
        id: u32,
        /// Output file (defaults to stdout)
        #[arg(short, long)]
        output: Option<PathBuf>,
    },
}

#[derive(Clone, ValueEnum)]
pub enum OutputFormat {
    Json,
    Toml,
    Table,
    Csv,
}

#[derive(Clone, ValueEnum)]
pub enum ExportFormat {
    Json,
    Csv,
}
