//! The `mif-retrieval` binary.
//!
//! Commands are added by later tasks of the concept plan
//! (`docs/specs/graph-rag/tasks.md`); the skeleton reports its version only.

use std::io::Write;
use std::process::ExitCode;

fn main() -> ExitCode {
    let line = concat!("mif-retrieval ", env!("CARGO_PKG_VERSION"));
    match writeln!(std::io::stdout(), "{line}") {
        Ok(()) => ExitCode::SUCCESS,
        Err(_) => ExitCode::FAILURE,
    }
}
