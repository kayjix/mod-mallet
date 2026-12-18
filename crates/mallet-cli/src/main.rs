//! The `mallet` command. Everything it does lives in the library half of
//! this crate so that it can be tested and documented.

use std::io::Write;
use std::process::ExitCode;

/// The allocator of the program: threads allocate from their own heaps
/// instead of queueing at the system's (ADR 0125). A declaration, no
/// logic; tests and fuzz targets keep the system allocator.
#[global_allocator]
static ALLOCATOR: mimalloc::MiMalloc = mimalloc::MiMalloc;

fn main() -> ExitCode {
    let mut stdout = std::io::stdout().lock();
    match mallet_cli::run(std::env::args_os(), &mut stdout) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            // If even stderr is gone there is nobody left to tell.
            let _ = writeln!(std::io::stderr().lock(), "error: {error:#}");
            ExitCode::FAILURE
        }
    }
}
