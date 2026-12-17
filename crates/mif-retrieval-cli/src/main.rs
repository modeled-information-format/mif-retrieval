//! The `mif-retrieval` binary.

mod eval;
mod run;

use std::io::Write;
use std::process::ExitCode;

use clap::{Parser, Subcommand};
use mif_problem::ToProblem;

/// Hybrid and graph retrieval over MIF documents.
#[derive(Debug, Parser)]
#[command(name = "mif-retrieval", version, about)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Debug, Subcommand)]
enum Command {
    /// Evaluation: gold sets, arms, and gates.
    #[command(subcommand)]
    Eval(eval::EvalCommand),
}

fn main() -> ExitCode {
    let result = match Cli::parse().command {
        Command::Eval(command) => command.run(),
    };
    match result {
        Ok(report) => {
            if write!(std::io::stdout(), "{report}").is_ok() {
                ExitCode::SUCCESS
            } else {
                ExitCode::FAILURE
            }
        },
        Err(error) => {
            let code = error.to_problem().exit_code.unwrap_or(1);
            let _ = writeln!(std::io::stderr(), "Error: {error}");
            ExitCode::from(code)
        },
    }
}
