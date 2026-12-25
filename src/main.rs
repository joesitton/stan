//! The `stan` program.

use std::env;
use std::process::ExitCode;

fn main() -> ExitCode {
    stan::cli::main(env::args_os())
}
