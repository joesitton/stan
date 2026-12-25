//! `stan check`: report files that drifted from stan.toml, and ways around the rules. Never writes.

use std::env;
use std::error::Error;
use std::io::{self, Write};
use std::process::ExitCode;

use clap::Args;
use serde::Serialize;

use crate::problems::Problem;
use crate::report::{Tone, badge, count, muted, print, print_json, strong};
use crate::{bypass, config, files, github, outputs, rules};

#[derive(Args)]
pub struct Options {
    /// Also check how GitHub merges pull requests, which needs gh
    #[arg(long)]
    github: bool,
    /// Print JSON
    #[arg(long)]
    json: bool,
}

#[derive(Serialize)]
struct JsonResult<'p> {
    problems: &'p [Problem],
}

/// Exits 1 when there are problems.
pub fn run(options: &Options) -> Result<ExitCode, Box<dyn Error>> {
    let rules = rules::load()?;
    let repo = config::require(&env::current_dir()?, &rules)?;
    let outputs = outputs::all(&repo.config, &rules);
    let changes = files::changes(&repo, &outputs)?;
    let mut problems: Vec<Problem> = changes.iter().map(Problem::from).collect();
    problems.extend(bypass::problems(&repo, &rules, &changes)?);
    if options.github {
        problems.extend(github::problems(&repo.root)?);
    }

    if options.json {
        print_json(&JsonResult { problems: &problems })?;
    } else {
        print(|out| write_text(out, &problems))?;
    }
    Ok(ExitCode::from(u8::from(!problems.is_empty())))
}

fn write_text(out: &mut dyn Write, problems: &[Problem]) -> io::Result<()> {
    if problems.is_empty() {
        return writeln!(out, "{}  This repo matches stan.toml.", badge("ok", Tone::Good));
    }
    writeln!(out, "{}", badge(&count(problems.len(), "problem"), Tone::Bad))?;
    for Problem { path, message, fix, .. } in problems {
        writeln!(out, "\n  {}\n  {message}\n  {}", strong(path), muted(fix))?;
    }
    Ok(())
}
