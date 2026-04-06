mod cli;
mod commands;
mod format;
mod interpret;
mod schema_registry;

use anyhow::Result;
use clap::Parser;

use cli::{Cli, Command};

fn main() -> Result<()> {
    let cli = Cli::parse();

    match cli.command {
        Command::Read {
            file,
            schema,
            id,
            search,
            format,
        } => commands::read::run(file, schema, id, search, format),
        Command::Create {
            input,
            output,
            schema,
        } => commands::create::run(input, output, schema),
        Command::Merge {
            base,
            patch,
            output,
            schema,
        } => commands::merge::run(base, patch, output, schema),
        Command::Export {
            file,
            schema,
            format,
        } => commands::export::run(file, schema, format),
        Command::Schema { name } => commands::schema::run(name),
        Command::Diff { a, b, schema } => commands::diff::run(a, b, schema),
        Command::Validate { file, schema } => commands::validate::run(file, schema),
        Command::Apply {
            input,
            base_dir,
            output_dir,
        } => commands::apply::run(input, base_dir, output_dir),
        Command::List => commands::list::run(),
        Command::CopyEntry {
            file,
            schema,
            id,
            output,
        } => commands::copy_entry::run(file, schema, id, output),
    }
}
