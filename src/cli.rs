//! Command line options and exit codes.

use std::error::Error;
use std::ffi::OsString;
use std::process::ExitCode;

use clap::{Parser, Subcommand};

use crate::commands::{apply, check, explain, init, lint, review, test};

/// Set up a repo with your standards, then check that it still matches them.
#[derive(Parser)]
#[command(name = "stan", version)]
struct Arguments {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Write a stan.toml for this repo, after a few questions
    Init(init::Options),
    /// Write the files stan generates, after asking
    Apply(apply::Options),
    /// Report files that drifted from stan.toml, and ways around the rules
    Check(check::Options),
    /// Print one rule, with its reason and examples
    Explain(explain::Options),
    /// List the rules that no tool checks, for the files that changed
    Review(review::Options),
    /// Check the repo's own rules, in .stan, against their examples
    Test(test::Options),
    /// Run a tool with stan's own rules, as part of mise run lint
    #[command(hide = true)]
    Lint(lint::Options),
}

/// Run the command in the arguments, which start with the program's name. Exits 0 when all is well, 1 on findings, and
/// 2 on a wrong option or configuration.
pub fn main(arguments: impl IntoIterator<Item = OsString>) -> ExitCode {
    match run(&Arguments::parse_from(arguments).command) {
        Ok(code) => code,
        Err(error) => {
            anstream::eprintln!("stan: {error}");
            ExitCode::from(2)
        }
    }
}

fn run(command: &Command) -> Result<ExitCode, Box<dyn Error>> {
    match command {
        Command::Init(options) => init::run(options),
        Command::Apply(options) => apply::run(options),
        Command::Check(options) => check::run(options),
        Command::Explain(options) => explain::run(options),
        Command::Review(options) => review::run(options),
        Command::Test(options) => test::run(options),
        Command::Lint(options) => lint::run(options),
    }
}
