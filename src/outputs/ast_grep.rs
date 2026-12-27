//! The rules that ast-grep checks, in its own format. `stan lint` hands them over, so the repo doesn't hold them.

use std::path::{Path, PathBuf};
use std::{fs, io};

use serde::Serialize;

use crate::config::Config;
use crate::files::Output;
use crate::rules::{Enforcement, Rule};
use crate::values::Glob;

pub const TOOL: (&str, &str) = ("ast-grep", "0.51.4");

/// An older stan wrote this file. Its rules were in `.stan/`, where stan deletes every file of its own that it no longer
/// knows.
pub fn old_output() -> Output {
    Output::File {
        path: "sgconfig.yml".to_owned(),
        text: None,
    }
}

/// The id and the text of every rule file that ast-grep needs.
pub fn rule_files(config: &Config, rules: &[&Rule]) -> Vec<(String, String)> {
    let parts = rules
        .iter()
        .flat_map(|rule| config.parts(rule).map(move |part| (rule, part)));
    let files = parts.flat_map(|(rule, part)| {
        let mut scope = format!("files: {}\n", json(&rule.globs(part.languages().first().copied())));
        let ignores: Vec<&str> = config.skipped_paths(rule).map(Glob::as_str).collect();
        if !ignores.is_empty() {
            scope += &format!("ignores: {}\n", json(&ignores));
        }
        part_files(rule, part, &scope)
    });
    files.collect()
}

/// The same as `rule_files`, for rules that look at every file.
pub fn test_files(config: &Config, rules: &[&Rule]) -> Vec<(String, String)> {
    let parts = rules
        .iter()
        .flat_map(|rule| config.parts(rule).map(move |part| (rule, part)));
    parts.flat_map(|(rule, part)| part_files(rule, part, "")).collect()
}

/// Put rule files in a folder, with the config that finds them there. Returns its path.
pub fn write(folder: &Path, files: Vec<(String, String)>) -> io::Result<PathBuf> {
    let rules = folder.join("rules");
    fs::create_dir(&rules)?;
    for (id, text) in files {
        fs::write(rules.join(format!("{id}.yml")), text)?;
    }
    let settings = folder.join("sgconfig.yml");
    fs::write(&settings, "ruleDirs: [rules]\n")?;
    Ok(settings)
}

/// Whether any rule needs ast-grep.
pub fn is_used(config: &Config, rules: &[&Rule]) -> bool {
    let mut parts = rules.iter().flat_map(|rule| config.parts(rule));
    parts.any(|part| matches!(part, Enforcement::AstGrep { .. }))
}

/// YAML reads JSON as it is, so this quotes whatever YAML would treat as special.
fn json(value: &(impl Serialize + ?Sized)) -> String {
    serde_json::to_string(value).expect("a rule is valid JSON")
}

/// The files for a part of a rule, one for each grammar of its language. `scope` says which files it looks at.
fn part_files(rule: &Rule, part: &Enforcement, scope: &str) -> Vec<(String, String)> {
    let Enforcement::AstGrep {
        language,
        rule: matcher,
        utils,
        fix,
    } = part
    else {
        return Vec::new();
    };
    let mut settings = format!(
        "severity: error\nmessage: {}\nnote: {}\n{scope}",
        json(fix),
        json(&format!("mise run stan explain {}", rule.id)),
    );
    if !utils.is_empty() {
        settings += &format!("utils: {}\n", json_block(utils));
    }
    settings += &format!("rule: {}\n", json_block(matcher));
    let ids = rule.ast_grep_ids(*language).into_iter();
    let files = ids.map(|(id, grammar)| {
        let text = format!("id: {id}\nlanguage: {grammar}\n{settings}");
        (id, text)
    });
    files.collect()
}

/// JSON over several lines. YAML wants the ones after the first to be indented.
fn json_block(value: &impl Serialize) -> String {
    let text = serde_json::to_string_pretty(value).expect("a rule is valid JSON");
    text.replace('\n', "\n  ")
}
