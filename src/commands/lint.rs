//! `stan lint`: run a tool with rules that only stan has. `mise run lint` calls it, and people don't have to.

use std::env;
use std::error::Error;
use std::fs;
use std::io;
use std::path::Path;
use std::process::{Command, ExitCode};

use clap::{Args, ValueEnum};

use crate::config::{self, Repo};
use crate::git;
use crate::outputs::{ast_grep, zizmor};
use crate::programs::not_started;

#[derive(Args)]
pub struct Options {
    /// The tool to run
    tool: Tool,
}

#[derive(Clone, Copy, ValueEnum)]
enum Tool {
    AstGrep,
    Zizmor,
}

/// Exits with the tool's own code, which is 0 when it finds nothing.
pub fn run(options: &Options) -> Result<ExitCode, Box<dyn Error>> {
    let repo = config::require(&env::current_dir()?)?;
    let folder = tempfile::Builder::new().prefix("stan-lint-").tempdir()?;
    let command = match options.tool {
        Tool::AstGrep => ast_grep_command(&repo, folder.path())?,
        Tool::Zizmor => zizmor_command(&repo, folder.path())?,
    };
    let Some(mut command) = command else {
        return Ok(ExitCode::SUCCESS);
    };
    let program = command.get_program().display().to_string();
    let done = command.current_dir(&repo.root).status();
    let done = done.map_err(|error| not_started(&command, &error))?;
    // Without a code, a signal ended it.
    let code = done.code().ok_or_else(|| format!("{program} was stopped"))?;
    Ok(ExitCode::from(u8::try_from(code)?))
}

fn ast_grep_command(repo: &Repo, folder: &Path) -> io::Result<Option<Command>> {
    let files = ast_grep::rule_files(&repo.config, &repo.config.active(&repo.rules));
    if files.is_empty() {
        return Ok(None);
    }
    let mut command = Command::new("ast-grep");
    command.arg("scan").arg("--config").arg(ast_grep::write(folder, files)?);
    // It also has to read hidden folders, such as .github. An ignore comment has to name the rules it is about.
    command.args(["--no-ignore", "hidden", "--globs", "!.git", "--error=no-suppress-all"]);
    Ok(Some(command))
}

fn zizmor_command(repo: &Repo, folder: &Path) -> Result<Option<Command>, Box<dyn Error>> {
    // It would also find its files by itself, but not the same ones as the rest of lint.
    let files = git::own_files(&repo.root, zizmor::files(), &repo.config.exclude)?;
    if files.is_empty() {
        return Ok(None);
    }
    let settings = folder.join("zizmor.yml");
    fs::write(&settings, zizmor::settings(&repo.config, &repo.rules))?;
    let mut command = Command::new("zizmor");
    command.args(["--offline", "--strict-collection", "--no-progress", "--config"]);
    command.arg(settings).arg("--").args(files);
    Ok(Some(command))
}
