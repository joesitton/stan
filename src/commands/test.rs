//! `stan test`: check that the repo's own rules report their bad examples and leave their good ones alone.

use std::collections::HashSet;
use std::env;
use std::error::Error;
use std::fs;
use std::io::{self, Write};
use std::path::Path;
use std::process::{Command, ExitCode, Output, Stdio};

use clap::Args;
use serde::{Deserialize, Serialize};

use crate::config::{self, Config, Language};
use crate::outputs::ast_grep;
use crate::programs::not_started;
use crate::report::{Tone, badge, count, muted, print, print_json, strong};
use crate::rules::{Enforcement, Example, Rule};

/// TypeScript with JSX, which needs a file ending of its own.
const TSX: &str = "tsx";

#[derive(Args)]
pub struct Options {
    /// Print JSON
    #[arg(long)]
    json: bool,
}

#[derive(Serialize)]
struct JsonResult<'p> {
    problems: &'p [Problem],
}

#[derive(Serialize)]
struct Problem {
    path: String,
    message: String,
}

/// What ast-grep prints for each place it reports.
#[derive(Deserialize)]
struct Match {
    #[serde(rename = "ruleId")]
    rule: String,
    file: String,
}

/// An example that has a file in the scratch folder.
struct Case<'r> {
    /// Such as bad example 1.
    name: String,
    /// Relative to the scratch folder.
    file: String,
    example: &'r Example,
    is_bad: bool,
}

/// Exits 1 when a rule doesn't do what its examples say.
pub fn run(options: &Options) -> Result<ExitCode, Box<dyn Error>> {
    let repo = config::require(&env::current_dir()?)?;
    let active = repo.config.active(&repo.rules);
    let own: Vec<&Rule> = active.into_iter().filter(|rule| rule.is_custom).collect();
    let folder = tempfile::Builder::new().prefix("stan-test-").tempdir()?;
    let cases: Vec<Vec<Case>> = own.iter().map(|rule| cases(&repo.config, rule)).collect();
    for case in cases.iter().flatten() {
        let path = folder.path().join(&case.file);
        fs::create_dir_all(path.parent().unwrap_or(folder.path()))?;
        fs::write(path, &case.example.code)?;
    }

    let matches = ast_grep_matches(&repo.config, &own, folder.path())?;
    let mut problems = Vec::new();
    for (rule, cases) in own.iter().zip(&cases) {
        for message in mistakes(&repo.config, rule, cases, &matches, folder.path())? {
            let path = rule.path();
            problems.push(Problem { path, message });
        }
    }

    if options.json {
        print_json(&JsonResult { problems: &problems })?;
    } else {
        print(|out| write_text(out, &problems, own.len()))?;
    }
    Ok(ExitCode::from(u8::from(!problems.is_empty())))
}

/// The examples of a rule, without those in a language that the repo doesn't use.
fn cases<'r>(config: &Config, rule: &'r Rule) -> Vec<Case<'r>> {
    let mut cases = Vec::new();
    for (kind, examples) in [("bad", &rule.bad), ("good", &rule.good)] {
        for (index, example) in examples.iter().enumerate() {
            let language = language(example);
            if language.is_some_and(|language| !config.uses(language)) {
                continue;
            }
            let extension = match language {
                _ if example.language == TSX => TSX,
                Some(language) => language.files()[0].trim_start_matches("*."),
                None => "txt",
            };
            let number = index + 1;
            cases.push(Case {
                name: format!("{kind} example {number}"),
                file: format!("examples/{}/{kind}-{number}.{extension}", rule.name()),
                example,
                is_bad: kind == "bad",
            });
        }
    }
    cases
}

/// The language of an example. None for one that isn't code in a language stan knows.
fn language(example: &Example) -> Option<Language> {
    match &*example.language {
        TSX => Some(Language::Typescript),
        name => Language::called(name),
    }
}

/// The rule and the file of everything that ast-grep reports in the examples. Every rule reads every file, whatever its
/// globs are, because the examples have made-up names.
fn ast_grep_matches(config: &Config, rules: &[&Rule], folder: &Path) -> Result<HashSet<(String, String)>, String> {
    let files = ast_grep::test_files(config, rules);
    if files.is_empty() {
        return Ok(HashSet::new());
    }
    let settings = ast_grep::write(folder, files).map_err(|error| error.to_string())?;
    let mut command = Command::new("ast-grep");
    command.args(["scan", "--json=compact", "--config"]).arg(settings);
    let done = finish(command.arg(".").current_dir(folder))?;
    let matches: Vec<Match> = serde_json::from_slice(&done.stdout).map_err(|_| {
        let reported = String::from_utf8_lossy(&done.stderr);
        // ast-grep names the rule, but can't know that its other grammar would accept it.
        let hint = if config.uses(Language::Typescript) {
            "\nA rule about JSX needs globs that end in .tsx, such as **/*.tsx, and no others."
        } else {
            ""
        };
        format!("ast-grep failed: {}{hint}", reported.trim())
    })?;
    let pairs = matches.into_iter().map(|found| {
        let file = found.file.trim_start_matches("./").to_owned();
        (found.rule, file)
    });
    Ok(pairs.collect())
}

/// Run a program that also uses its exit code to say what it found.
fn finish(command: &mut Command) -> Result<Output, String> {
    let done = command.stdin(Stdio::null()).output();
    done.map_err(|error| not_started(command, &error))
}

/// What is wrong with one rule.
fn mistakes(
    config: &Config,
    rule: &Rule,
    cases: &[Case],
    matches: &HashSet<(String, String)>,
    folder: &Path,
) -> Result<Vec<String>, String> {
    let parts: Vec<&Enforcement> = config.parts(rule).collect();
    let mut mistakes = Vec::new();
    // Whether each part has reported a bad example.
    let mut is_proven: Vec<bool> = parts.iter().map(|part| part.question().is_some()).collect();
    let mut has_missed = false;
    for case in cases {
        let name = &case.name;
        let mut has_part = false;
        let mut is_reported = false;
        for (index, part) in parts.iter().enumerate().filter(|(_, part)| is_about(rule, part, case)) {
            has_part = true;
            if !reports(rule, part, case, matches, folder)? {
                continue;
            }
            if case.is_bad {
                is_proven[index] = true;
                is_reported = true;
            } else {
                mistakes.push(format!("{} reports {name}", part.tool()));
            }
        }
        if !has_part {
            let language = &case.example.language;
            mistakes.push(format!("nothing in the rule checks {name}, which is in '{language}'"));
        } else if case.is_bad && !is_reported && parts.iter().all(|part| !is_judged(rule, part, case)) {
            has_missed = true;
            mistakes.push(format!("nothing reports {name}"));
        }
    }
    // An example that nothing reports already says as much.
    if !has_missed {
        let idle = parts.iter().zip(is_proven).filter(|(_, is_proven)| !is_proven);
        mistakes.extend(idle.map(|(part, _)| {
            let languages = part.languages().iter().map(|language| format!(" {}", language.name()));
            let languages: String = languages.collect();
            format!("{} reports no bad{languages} example", part.tool())
        }));
    }
    Ok(mistakes)
}

fn is_about(rule: &Rule, part: &Enforcement, case: &Case) -> bool {
    let named = part.languages();
    let language = language(case.example);
    if !named.is_empty() {
        return language.is_some_and(|language| named.contains(&language));
    }
    Language::called(rule.folder()).is_none_or(|own| language == Some(own))
}

fn reports(
    rule: &Rule,
    part: &Enforcement,
    case: &Case,
    matches: &HashSet<(String, String)>,
    folder: &Path,
) -> Result<bool, String> {
    match part {
        Enforcement::AstGrep { language, .. } => {
            let mut ids = rule.ast_grep_ids(*language).into_iter();
            Ok(ids.any(|(id, _)| matches.contains(&(id, case.file.clone()))))
        }
        Enforcement::GitGrep { regex, .. } => {
            let mut git = Command::new("git");
            git.args(["grep", "--no-index", "-qE", "-e", regex, "--", &case.file]);
            let done = finish(git.current_dir(folder))?;
            match done.status.code() {
                Some(0) => Ok(true),
                Some(1) => Ok(false),
                _ => {
                    let reported = String::from_utf8_lossy(&done.stderr);
                    Err(format!("{}: git grep failed: {}", rule.path(), reported.trim()))
                }
            }
        }
        _ => Ok(false),
    }
}

/// Whether only a reviewer can say if the example is bad.
fn is_judged(rule: &Rule, part: &Enforcement, case: &Case) -> bool {
    part.question().is_some() && is_about(rule, part, case)
}

fn write_text(out: &mut dyn Write, problems: &[Problem], total: usize) -> io::Result<()> {
    if total == 0 {
        return writeln!(out, "{}  This repo has no rules of its own.", badge("ok", Tone::Good));
    }
    if problems.is_empty() {
        let rules = count(total, "rule");
        return writeln!(out, "{}  The examples of {rules} hold.", badge("ok", Tone::Good));
    }
    writeln!(out, "{}", badge(&count(problems.len(), "problem"), Tone::Bad))?;
    for Problem { path, message } in problems {
        writeln!(out, "\n  {}\n  {}", strong(path), muted(message))?;
    }
    Ok(())
}
