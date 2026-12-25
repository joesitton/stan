//! Show what stan finds in a real repo, and check that it keeps the repo working.
//!
//! Clones the repo to a scratch directory, runs its own checks, and lets stan write its files. Then it runs stan's
//! lint and typecheck, formats the code, and runs the repo's checks again. The repo itself is never changed: a symlink
//! that leads out of the clone is refused. Exits 1 when a check of the repo fails after stan, and 2 when the repo is
//! refused or a check already fails before.

use std::error::Error;
use std::ffi::{OsStr, OsString};
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};
use std::{env, fs, io};

use clap::Parser;

/// Show what stan finds in a real repo, on a scratch clone, and check that it keeps the repo working.
#[derive(Parser)]
struct Arguments {
    repo: PathBuf,
    /// The commit to try; changes that aren't committed are left out
    #[arg(long, default_value = "HEAD", value_name = "COMMIT")]
    at: String,
    /// The stan.toml to use instead of the repo's own
    #[arg(long, value_name = "FILE")]
    config: Option<PathBuf>,
    /// A file of the repo that stan may replace; repeatable
    #[arg(long, value_name = "FILE")]
    replace: Vec<String>,
    /// One of the repo's own checks; repeatable
    #[arg(long, required = true, value_name = "COMMAND")]
    run: Vec<String>,
    /// Keep the scratch clone
    #[arg(long)]
    keep: bool,
}

fn main() -> Result<ExitCode, Box<dyn Error>> {
    let arguments = Arguments::parse();
    let mut scratch = tempfile::Builder::new().prefix("stan-try-").tempdir()?;
    scratch.disable_cleanup(arguments.keep);
    let clone = scratch.path().canonicalize()?.join("repo");
    clone_at(&arguments.repo, &arguments.at, &clone)?;

    let outside = links_outside(&clone)?;
    if !outside.is_empty() {
        eprintln!(
            "refused, these links are broken or lead outside the clone: {}",
            outside.join(", ")
        );
        return Ok(ExitCode::from(2));
    }
    if let Some(config) = &arguments.config {
        fs::copy(config, clone.join("stan.toml"))?;
    }
    env::set_current_dir(&clone)?;
    if arguments.keep {
        println!("clone: {}", clone.display());
    }

    if !all_pass("before", &arguments.run)? {
        return Ok(ExitCode::from(2));
    }
    let replace = arguments.replace.iter().flat_map(|file| ["--replace", file]);
    if stan(["apply", "--yes"].into_iter().chain(replace)) != ExitCode::SUCCESS {
        return Err("stan apply failed".into());
    }
    // What these find is the result of the trial, not a failure of it.
    let _ = stan(["check"]);
    for command in ["mise run lint", "mise run typecheck"] {
        passes("stan", command)?;
    }
    if !passes("stan", "mise run format")? {
        return Err("mise run format failed".into());
    }
    passes("formatted", "mise run lint")?;
    let passed = all_pass("after", &arguments.run)?;
    Ok(ExitCode::from(u8::from(!passed)))
}

/// Clone a repo without a way back to it, so that nothing in the clone can push.
fn clone_at(repo: &Path, commit: &str, clone: &Path) -> Result<(), Box<dyn Error>> {
    let (repo, target) = (repo.canonicalize()?, clone.as_os_str());
    let clone_options = ["clone", "--quiet", "--no-checkout"].map(OsStr::new);
    git(&repo, &[&clone_options[..], &[repo.as_os_str(), target]].concat())?;
    git(clone, &["checkout", "--quiet", "--detach", commit].map(OsStr::new))?;
    git(clone, &["remote", "remove", "origin"].map(OsStr::new))?;
    Ok(())
}

/// What git prints.
fn git(directory: &Path, arguments: &[&OsStr]) -> Result<String, Box<dyn Error>> {
    let done = Command::new("git").args(arguments).current_dir(directory).output()?;
    if !done.status.success() {
        return Err(format!("git failed: {}", String::from_utf8_lossy(&done.stderr).trim_end()).into());
    }
    Ok(String::from_utf8(done.stdout)?)
}

/// The symlinks through which a check or a fix could write outside the clone.
fn links_outside(clone: &Path) -> Result<Vec<String>, Box<dyn Error>> {
    let listed = git(clone, &["ls-files", "-z"].map(OsStr::new))?;
    let leads_outside = |path: &&str| {
        let path = clone.join(path);
        path.is_symlink() && !path.canonicalize().is_ok_and(|target| target.starts_with(clone))
    };
    let links = listed.split_terminator('\0').filter(leads_outside);
    Ok(links.map(str::to_owned).collect())
}

/// Run every command, also after one fails.
fn all_pass(stage: &str, commands: &[String]) -> io::Result<bool> {
    let mut passed = true;
    for command in commands {
        passed &= passes(stage, command)?;
    }
    Ok(passed)
}

fn passes(stage: &str, command: &str) -> io::Result<bool> {
    let done = Command::new("bash").args(["-c", command]).output()?;
    if done.status.success() {
        println!("{stage}: {command}: passed");
    } else {
        println!("{stage}: {command}: FAILED ({})", done.status);
        println!("{}", String::from_utf8_lossy(&done.stdout));
        println!("{}", String::from_utf8_lossy(&done.stderr));
    }
    Ok(done.status.success())
}

/// Run this checkout's stan in the clone, which is the current directory.
fn stan<'a>(arguments: impl IntoIterator<Item = &'a str>) -> ExitCode {
    let arguments = arguments.into_iter().map(OsString::from);
    stan::cli::main([OsString::from("stan")].into_iter().chain(arguments))
}
