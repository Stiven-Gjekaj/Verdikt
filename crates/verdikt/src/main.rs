//! The `verdikt` command line tool.

mod check;
mod cli;
mod color;
mod input;
mod registry;
mod render;
#[cfg(feature = "tui")]
mod tui;

use clap::Parser;
use std::process::ExitCode;

fn main() -> ExitCode {
    let cli = cli::Cli::parse();
    let result = match cli.command {
        cli::Command::Check(args) => check::check(args),
        cli::Command::Registry(command) => registry::run(command),
        #[cfg(feature = "tui")]
        cli::Command::Tui(args) => tui::tui(args),
    };
    match result {
        Ok(code) => ExitCode::from(code as u8),
        Err(e) => {
            // A closed pipe, for example `verdikt check ... | head`, is not
            // an error that the user must see.
            if let Some(io) = e.downcast_ref::<std::io::Error>()
                && io.kind() == std::io::ErrorKind::BrokenPipe
            {
                return ExitCode::SUCCESS;
            }
            eprintln!("error: {e}");
            ExitCode::from(2)
        }
    }
}
