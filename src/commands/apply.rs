//! `stan apply`: write the files stan generates, after showing which ones and asking.

use std::env;
use std::error::Error;
use std::io::{self, IsTerminal, Write};
use std::path::Path;
use std::process::ExitCode;

use clap::Args;
use serde::Serialize;

use crate::config;
use crate::files::{self, Action, Change, Output};
use crate::outputs::{self, ast_grep};
use crate::report::{Tone, badge, colored_diff, columns, count, muted, print, print_json};
use crate::rules::{self, GUIDE};

/// The groups of the list in order, with the badge for each and the note beside it.
const GROUPS: [(Action, &str, Tone, &str); 5] = [
    (Action::New, "new", Tone::Good, ""),
    (Action::Update, "update", Tone::Info, ""),
    (Action::Edit, "edit", Tone::Info, "one section in each"),
    (Action::Replace, "replace", Tone::Warning, "stan didn't write this"),
    (Action::Delete, "delete", Tone::Info, "no longer needed"),
];

#[derive(Args)]
pub struct Options {
    /// Write without asking
    #[arg(long)]
    yes: bool,
    /// Replace a file stan didn't write, named from the repo's root; repeatable
    #[arg(long, value_name = "FILE")]
    replace: Vec<String>,
    /// Print the written files as JSON; needs --yes
    #[arg(long, requires = "yes")]
    json: bool,
}

#[derive(Serialize)]
struct JsonResult<'c> {
    files: Vec<JsonFile<'c>>,
}

#[derive(Serialize)]
struct JsonFile<'c> {
    path: &'c str,
    action: Action,
}

/// What the user chose to do with the changes.
struct Choice {
    accepted: Vec<Change>,
    /// Files stan didn't write, which the user keeps.
    kept: Vec<Change>,
}

#[derive(Clone, Eq, PartialEq)]
enum Answer {
    Yes,
    No,
    Diff,
}

impl<'c> From<&'c Change> for JsonFile<'c> {
    fn from(change: &'c Change) -> Self {
        Self {
            path: &change.path,
            action: change.action,
        }
    }
}

/// Exits 1 when the user leaves a file different from what stan.toml asks for.
pub fn run(options: &Options) -> Result<ExitCode, Box<dyn Error>> {
    let rules = rules::load()?;
    let repo = config::require(&env::current_dir()?, &rules)?;
    let outputs = outputs::all(&repo.config, &rules);
    refuse_unknown(&options.replace, &outputs)?;
    let changes = files::changes(&repo, &outputs)?;

    if !options.json {
        print(|out| write_list(out, &changes))?;
    }
    if changes.is_empty() && !options.json {
        return Ok(ExitCode::SUCCESS);
    }
    let choice = if options.yes {
        refuse_unnamed(&changes, &options.replace)?;
        Some(Choice {
            accepted: changes,
            kept: Vec::new(),
        })
    } else {
        choose(changes, &options.replace)?
    };
    let Some(Choice { accepted, kept }) = choice else {
        print(|out| writeln!(out, "Nothing was written."))?;
        return Ok(ExitCode::from(1));
    };
    write_files(&accepted, &repo.root)?;

    if options.json {
        print_json(&JsonResult {
            files: accepted.iter().map(JsonFile::from).collect(),
        })?;
    } else {
        print(|out| write_result(out, &accepted, &kept))?;
    }
    Ok(ExitCode::from(u8::from(!kept.is_empty())))
}

fn refuse_unknown(names: &[String], outputs: &[Output]) -> Result<(), String> {
    let is_generated = |name: &String| outputs.iter().any(|output| output.is_needed() && output.path() == name);
    match names.iter().find(|name| !is_generated(name)) {
        Some(name) => Err(format!("--replace {name}: stan doesn't generate that file")),
        None => Ok(()),
    }
}

fn write_list(out: &mut dyn Write, changes: &[Change]) -> io::Result<()> {
    if changes.is_empty() {
        return writeln!(out, "{}  Every file matches stan.toml.", badge("ok", Tone::Good));
    }
    let widths = changes.iter().map(|change| shown(change).len());
    let width = widths.max().unwrap_or_default();
    for (action, name, tone, note) in GROUPS {
        let mut paths: Vec<&str> = changes
            .iter()
            .filter(|change| change.action == action)
            .map(shown)
            .collect();
        paths.dedup();
        if paths.is_empty() {
            continue;
        }
        let gap = if note.is_empty() { "" } else { "  " };
        writeln!(out, "{}{gap}{}\n", badge(name, tone), muted(note))?;
        writeln!(out, "{}", columns(&paths, width))?;
    }
    Ok(())
}

/// The path to list for a change. Some folders are all stan's, so only the folder is listed. A file that would be replaced
/// is always named.
fn shown(change: &Change) -> &str {
    let is_inside = |folder: &&str| change.action != Action::Replace && change.path.starts_with(folder);
    let folder = [ast_grep::FOLDER, GUIDE].into_iter().find(is_inside);
    folder.unwrap_or(&change.path)
}

/// Without a terminal, a file stan didn't write is only replaced when it is named.
fn refuse_unnamed(changes: &[Change], names: &[String]) -> Result<(), String> {
    let unnamed: Vec<&str> = changes
        .iter()
        .filter(|change| needs_consent(change, names))
        .map(|change| change.path.as_str())
        .collect();
    if unnamed.is_empty() {
        return Ok(());
    }
    let them = if unnamed.len() == 1 { "it" } else { "them" };
    Err(format!(
        "stan didn't write {}; to replace {them}, pass --replace {}",
        unnamed.join(", "),
        unnamed.join(" --replace ")
    ))
}

fn needs_consent(change: &Change, names: &[String]) -> bool {
    change.action == Action::Replace && !names.contains(&change.path)
}

/// Ask about each file stan didn't write, then about writing at all. None when nothing should be written.
fn choose(changes: Vec<Change>, names: &[String]) -> Result<Option<Choice>, Box<dyn Error>> {
    if !io::stdin().is_terminal() || !io::stderr().is_terminal() {
        let message = "there is no terminal to ask in, so nothing was written; pass --yes to write these files";
        return Err(message.into());
    }
    match ask_all(changes, names) {
        // Ctrl-C or Escape.
        Err(error) if error.kind() == io::ErrorKind::Interrupted => Ok(None),
        choice => Ok(choice?),
    }
}

fn ask_all(changes: Vec<Change>, names: &[String]) -> io::Result<Option<Choice>> {
    let (mut accepted, mut kept) = (Vec::new(), Vec::new());
    for change in changes {
        let question = format!("Replace {}?", change.path);
        if !needs_consent(&change, names) || ask(&question, &[&change])? {
            accepted.push(change);
        } else {
            kept.push(change);
        }
    }
    if accepted.is_empty() {
        return Ok(None);
    }
    let question = format!("Write {}?", count(accepted.len(), "file"));
    let is_wanted = ask(&question, &accepted.iter().collect::<Vec<_>>())?;
    Ok(is_wanted.then_some(Choice { accepted, kept }))
}

/// Ask until the answer is yes or no, showing the changes in between on request.
fn ask(question: &str, changes: &[&Change]) -> io::Result<bool> {
    loop {
        let answer = cliclack::select(question)
            .item(Answer::Yes, "Yes", "")
            .item(Answer::No, "No", "")
            .item(Answer::Diff, "Show the diff", "")
            .initial_value(Answer::No)
            .interact()?;
        match answer {
            Answer::Yes => return Ok(true),
            Answer::No => return Ok(false),
            Answer::Diff => {
                let diffs: String = changes.iter().map(|change| colored_diff(&change.diff())).collect();
                print(|out| writeln!(out, "{diffs}"))?;
            }
        }
    }
}

/// Write the files in order. An error also says how many were written before it.
fn write_files(changes: &[Change], root: &Path) -> Result<(), String> {
    for (written, change) in changes.iter().enumerate() {
        let were = if written == 1 { "was" } else { "were" };
        change.write(root).map_err(|error| match written {
            0 => error,
            _ => format!(
                "{error}\n{} {were} already written; run stan apply again to write the rest",
                count(written, "file")
            ),
        })?;
    }
    Ok(())
}

fn write_result(out: &mut dyn Write, accepted: &[Change], kept: &[Change]) -> io::Result<()> {
    write!(out, "Wrote {}.", count(accepted.len(), "file"))?;
    if !kept.is_empty() {
        let paths: Vec<&str> = kept.iter().map(|change| change.path.as_str()).collect();
        write!(out, " Skipped {}.", paths.join(", "))?;
    }
    writeln!(out)
}
