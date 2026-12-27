//! `stan review`: list the rules that no tool checks, with the changed files each one is about. stan itself judges
//! nothing.

use std::collections::BTreeSet;
use std::env;
use std::error::Error;
use std::io::{self, Write};
use std::path::Path;
use std::process::ExitCode;

use clap::Args;
use serde::Serialize;

use crate::config::{self, Config, Repo};
use crate::files::{self, Output};
use crate::report::{Tone, badge, count, muted, print, print_json, strong};
use crate::rules::{Enforcement, Rule};
use crate::values::Glob;
use crate::{git, outputs};

#[derive(Args)]
pub struct Options {
    /// The branch or commit that the change starts from, such as main
    #[arg(long)]
    base: String,
    /// Print JSON
    #[arg(long)]
    json: bool,
}

/// The work since it left the base, also what isn't committed yet.
struct Work<'a> {
    repo: &'a Repo,
    /// The commit that the work started from.
    start: String,
    outputs: &'a [Output],
}

/// The files that someone has to review.
#[derive(Eq, PartialEq, Serialize)]
struct Changed {
    files: BTreeSet<String>,
    deleted: BTreeSet<String>,
}

/// A question to answer about some files.
#[derive(Serialize)]
struct Review<'r> {
    id: &'r str,
    title: &'r str,
    question: &'r str,
    #[serde(flatten)]
    changed: Changed,
}

#[derive(Serialize)]
struct JsonResult<'r> {
    rules: &'r [Review<'r>],
}

impl Work<'_> {
    /// What changed out of the files that match a glob. Leaves out what stan writes and deletes.
    fn changed(&self, globs: &[&str], skipped: &[&Glob]) -> Result<Changed, String> {
        let list = |arguments: &[&str]| git::files(&self.repo.root, arguments, globs, skipped.iter().copied());
        let diff = |filter: &str| {
            let options = ["--name-only", "-z", "--relative", "--find-renames", filter];
            list(&[&["diff"], &options[..], &[self.start.as_str()]].concat())
        };
        let mut files = diff("--diff-filter=d")?;
        files.extend(list(&["ls-files", "-z", "--others", "--exclude-standard"])?);
        // A submodule is a folder.
        files.retain(|path| self.repo.root.join(path).is_file());
        let mut deleted = diff("--diff-filter=D")?;
        // git also calls a file deleted when it only stopped tracking it.
        deleted.retain(|path| !files.contains(path) && !self.was_generated(path));
        files.retain(|path| !self.is_generated(path));
        Ok(Changed { files, deleted })
    }

    /// Whether a file that is gone was one of stan's, which it deletes when the repo no longer needs them.
    fn was_generated(&self, path: &str) -> bool {
        // The repo's own rules are Markdown files. An older stan kept its generated ones beside them.
        let is_old = Path::new(path).starts_with(files::FOLDER) && path.ends_with(".yml");
        is_old || self.whole_files().any(|output| output.path() == path)
    }

    /// Without the files that are the repo's own, apart from a section.
    fn whole_files(&self) -> impl Iterator<Item = &Output> {
        let outputs = self.outputs.iter();
        outputs.filter(|output| matches!(output, Output::File { .. }))
    }

    fn is_generated(&self, path: &str) -> bool {
        self.whole_files()
            .any(|output| output.is_needed() && output.path() == path)
    }
}

impl Changed {
    fn total(&self) -> usize {
        self.files.len() + self.deleted.len()
    }
}

pub fn run(options: &Options) -> Result<ExitCode, Box<dyn Error>> {
    let repo = config::require(&env::current_dir()?)?;
    let start = git::shared_commit(&repo.root, &options.base);
    let work = Work {
        repo: &repo,
        start: start.map_err(|problem| format!("--base {}: {problem}", options.base))?,
        outputs: &outputs::all(&repo, &repo.rules)?,
    };
    let all = work.changed(&["**"], &repo.config.exclude.iter().collect::<Vec<_>>())?;
    let reviews = if all.total() == 0 {
        Vec::new()
    } else {
        reviews(&work, &repo.config.active(&repo.rules))?
    };

    if options.json {
        print_json(&JsonResult { rules: &reviews })?;
    } else {
        print(|out| write_text(out, &reviews, all.total()))?;
    }
    Ok(ExitCode::SUCCESS)
}

/// The rule's globs for the languages of the part that the repo uses.
fn globs<'r>(config: &Config, rule: &'r Rule, part: &Enforcement) -> Vec<&'r str> {
    let languages = part.languages();
    if languages.is_empty() {
        return rule.globs(None);
    }
    let used = languages.iter().filter(|language| config.uses(**language));
    used.flat_map(|language| rule.globs(Some(*language))).collect()
}

fn reviews<'r>(work: &Work, rules: &[&'r Rule]) -> Result<Vec<Review<'r>>, String> {
    let config = &work.repo.config;
    let mut reviews = Vec::new();
    for rule in rules {
        let skipped: Vec<&Glob> = config.skipped_paths(rule).collect();
        for part in config.parts(rule) {
            let Some(question) = part.question() else {
                continue;
            };
            let changed = work.changed(&globs(config, rule, part), &skipped)?;
            if changed.total() > 0 {
                reviews.push(Review {
                    id: &rule.id,
                    title: &rule.title,
                    question,
                    changed,
                });
            }
        }
    }
    Ok(reviews)
}

fn write_text(out: &mut dyn Write, reviews: &[Review], total: usize) -> io::Result<()> {
    if reviews.is_empty() {
        return writeln!(out, "{}  No changed file needs a review.", badge("ok", Tone::Good));
    }
    let title = format!("{} to review", count(reviews.len(), "rule"));
    writeln!(out, "{}  {}", badge(&title, Tone::Info), count(total, "changed file"))?;
    for (changed, reviews) in by_files(reviews) {
        let (rules, files) = (count(reviews.len(), "rule"), count(changed.total(), "file"));
        writeln!(out, "\n{rules} about {files}:\n")?;
        for file in &changed.files {
            writeln!(out, "  {}", muted(file))?;
        }
        for file in &changed.deleted {
            writeln!(out, "  {}", muted(&format!("{file} (deleted)")))?;
        }
        for review in reviews {
            writeln!(out, "\n  {}\n  {}", strong(review.id), review.question)?;
        }
    }
    let form = "rule id, file:line, what is wrong, the fix";
    writeln!(out, "\nReport each violation as: {form}")
}

/// The reviews in groups that are about the same files. Most rules are, and each list should only be there once.
fn by_files<'a, 'r>(reviews: &'a [Review<'r>]) -> Vec<(&'a Changed, Vec<&'a Review<'r>>)> {
    let mut groups: Vec<(&Changed, Vec<&Review>)> = Vec::new();
    for review in reviews {
        match groups.iter_mut().find(|(changed, _)| **changed == review.changed) {
            Some((_, group)) => group.push(review),
            None => groups.push((&review.changed, vec![review])),
        }
    }
    groups
}
