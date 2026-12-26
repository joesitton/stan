//! `.stan/`: the rules that a repo adds to stan's own, in the same form and the same folders.

use std::collections::BTreeSet;
use std::fs;
use std::io;
use std::path::Path;

use crate::config::{Config, Feature, Language};
use crate::files::{self, FOLDER};
use crate::rules::{Enforcement, Rule};

/// The rules in the repo's `.stan` folder, sorted by id. Every other file in there is an error, because a rule with a
/// typo in its path would otherwise be off without anyone noticing.
pub fn load(root: &Path, built_in: &[Rule]) -> Result<Vec<Rule>, String> {
    let mut rules: Vec<Rule> = Vec::new();
    for folder in names_in(root, FOLDER)? {
        let folder_path = format!("{FOLDER}/{folder}");
        if !root.join(&folder_path).is_dir() {
            refuse_unless_old(root, &folder_path)?;
            continue;
        }
        for file in names_in(root, &folder_path)? {
            let path = format!("{folder_path}/{file}");
            let is_known = folder == "shared" || folder == "github" || Language::called(&folder).is_some();
            let Some(name) = file.strip_suffix(".md").filter(|name| is_known && is_name(name)) else {
                refuse_unless_old(root, &path)?;
                continue;
            };
            let text = fs::read_to_string(root.join(&path)).map_err(|error| format!("{path}: {error}"))?;
            let rule = Rule::custom(&format!("{folder}/{name}"), &text)?;
            validate(&rule).map_err(|problem| format!("{path}: {problem}"))?;
            // Tools report a rule without its folder, and the second one by a name would replace the first.
            let names = rule.names();
            for other in built_in.iter().chain(&rules) {
                if let Some(taken) = other.names().iter().find(|name| names.contains(name)) {
                    let id = &other.id;
                    return Err(format!(
                        "{path}: {id} already uses the name {taken}; choose another one"
                    ));
                }
            }
            rules.push(rule);
        }
    }
    Ok(rules)
}

/// Refuse a rule that would never be checked, because the repo doesn't use what its folder is about.
pub fn refuse_idle(config: &Config, rules: &[Rule]) -> Result<(), String> {
    for rule in rules.iter().filter(|rule| rule.is_custom) {
        let missing = match Language::called(rule.folder()) {
            Some(language) if !config.uses(language) => format!("{} in languages", language.name()),
            None if rule.is_about_workflows() && !config.has(Feature::Ci) => "ci in features".to_owned(),
            // Every part of a shared rule can be about languages that the repo doesn't use.
            _ if config.parts(rule).next().is_none() => {
                let languages = rule.enforce.iter().flat_map(Enforcement::languages);
                let names: BTreeSet<&str> = languages.map(|language| language.name()).collect();
                let names: Vec<&str> = names.into_iter().collect();
                format!("{} in languages", names.join(" or "))
            }
            _ => continue,
        };
        return Err(format!("{}: stan.toml doesn't have {missing}", rule.path()));
    }
    Ok(())
}

/// The names in a folder of the repo, sorted. Leaves out hidden ones, such as .DS_Store.
fn names_in(root: &Path, folder: &str) -> Result<Vec<String>, String> {
    let fail = |error: io::Error| format!("{folder}: {error}");
    let entries = match fs::read_dir(root.join(folder)) {
        Ok(entries) => entries,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(error) => return Err(fail(error)),
    };
    let mut names = Vec::new();
    for entry in entries {
        names.push(entry.map_err(fail)?.file_name().display().to_string());
    }
    names.retain(|name| !name.starts_with('.'));
    names.sort_unstable();
    Ok(names)
}

/// An older stan kept generated files in here, which stan apply deletes.
fn refuse_unless_old(root: &Path, path: &str) -> Result<(), String> {
    let full = root.join(path);
    if full.is_dir() && path.starts_with(&format!("{FOLDER}/ast-grep/")) {
        let mut names = names_in(root, path)?.into_iter();
        return names.try_for_each(|name| refuse_unless_old(root, &format!("{path}/{name}")));
    }
    if fs::read_to_string(&full).is_ok_and(|text| files::is_managed(&text)) {
        return Ok(());
    }
    Err(format!(
        "{path}: not a rule; a rule is a file such as {FOLDER}/python/no-print.md, in shared, github or the folder of a \
         language, with a name of lowercase letters, digits and dashes"
    ))
}

/// The name becomes part of a command and of a link.
fn is_name(name: &str) -> bool {
    let is_allowed = |c: char| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-';
    !name.is_empty() && name.chars().all(is_allowed) && !name.starts_with('-')
}

fn validate(rule: &Rule) -> Result<(), String> {
    if rule.enforce.is_empty() {
        return Err("needs an [[enforce]] table".to_owned());
    }
    if rule.applies.is_empty() {
        return Err("applies needs a glob, such as **/*.py".to_owned());
    }
    // git and ast-grep don't agree on these, and git finds no file at all for braces.
    if let Some(glob) = rule
        .applies
        .iter()
        .find(|glob| glob.contains(['{', '}', '[', ']', '?', '!', '\\']))
    {
        return Err(format!(
            "applies has '{glob}'; name one glob for each ending, with only * and **"
        ));
    }
    for (index, part) in rule.enforce.iter().enumerate() {
        // Tools report both under one name.
        let is_twin = |other: &Enforcement| other.tool() == part.tool() && other.languages() == part.languages();
        if rule.enforce[..index].iter().any(is_twin) {
            let tool = part.tool();
            return Err(format!(
                "has two {tool} tables for the same files; make them one, or two rules"
            ));
        }
        let named = match part {
            Enforcement::AstGrep { language, .. } => {
                if rule.is_about_workflows() {
                    let message = "a rule in .stan/github can't use ast-grep, only git-grep and reviewer";
                    return Err(message.to_owned());
                }
                let in_language_folder = Language::called(rule.folder()).is_some();
                if language.is_none() && !in_language_folder {
                    return Err("ast-grep needs a language here, such as language = \"python\"".to_owned());
                }
                language.as_slice()
            }
            Enforcement::GitGrep { language, .. } => language.as_slice(),
            Enforcement::Reviewer { languages, .. } => languages,
            part => {
                let tool = part.tool();
                return Err(format!(
                    "a rule in {FOLDER} can't use {tool}, only ast-grep, git-grep and reviewer"
                ));
            }
        };
        if !named.is_empty() && !rule.is_shared() {
            return Err("only a rule in shared names a language".to_owned());
        }
        if let Some(language) = named.iter().find(|language| rule.globs(Some(**language)).is_empty()) {
            return Err(format!("applies has no glob for {} files", language.title()));
        }
    }
    Ok(())
}
