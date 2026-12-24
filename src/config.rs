//! `stan.toml`: find it, read it, and refuse a mistake with its line.

use std::fs;
use std::io;
use std::ops::Range;
use std::path::Path;

use serde::Deserialize;
use toml::Spanned;

use crate::rules::Rule;

const FILE: &str = "stan.toml";

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Config {
    /// The stan version that generated the repo's files.
    pub version: String,
    pub preset: Preset,
    pub languages: Vec<Language>,
    /// Globs of generated code, which every tool skips.
    #[serde(default)]
    pub exclude: Vec<String>,
    pub python: Option<Python>,
    #[serde(default)]
    pub commands: Commands,
    #[serde(default, rename = "exception")]
    pub exceptions: Vec<Exception>,
}

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Preset {
    Base,
}

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Language {
    Python,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Python {
    pub version: String,
    /// The folders that hold the repo's own code.
    pub source: Vec<String>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Commands {
    /// Runs after stan's own lint commands.
    #[serde(default)]
    pub lint_extra: Vec<String>,
    /// Replaces stan's test command.
    pub test: Option<String>,
    /// Replaces stan's typecheck command.
    pub typecheck: Option<String>,
}

/// A rule that is off, for some paths or for the whole repo.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Exception {
    pub rule: Spanned<String>,
    /// None covers the whole repo.
    pub paths: Option<Spanned<Vec<String>>>,
    pub reason: Spanned<String>,
}

impl Config {
    fn parse(text: &str, rules: &[Rule]) -> Result<Self, String> {
        let config: Self = toml::from_str(text).map_err(|error| match error.span() {
            Some(span) => problem(text, &span, error.message()),
            None => format!("{FILE}: {}", error.message()),
        })?;
        for exception in &config.exceptions {
            exception
                .validate(rules)
                .map_err(|(span, message)| problem(text, &span, &message))?;
        }
        Ok(config)
    }
}

impl Exception {
    fn validate(&self, rules: &[Rule]) -> Result<(), (Range<usize>, String)> {
        let id = self.rule.get_ref();
        if !rules.iter().any(|rule| rule.id == *id) {
            return Err((self.rule.span(), format!("no rule is called '{id}'")));
        }
        if let Some(paths) = self.paths.as_ref().filter(|paths| paths.get_ref().is_empty()) {
            let message = "name at least one path, or leave out paths to cover the whole repo";
            return Err((paths.span(), message.to_owned()));
        }
        if self.reason.get_ref().trim().is_empty() {
            return Err((self.reason.span(), "an exception needs a reason".to_owned()));
        }
        Ok(())
    }
}

/// The configuration of the repo a directory is in, or None when it has none. The search stops at the git root.
pub fn find(directory: &Path, rules: &[Rule]) -> Result<Option<Config>, String> {
    for candidate in directory.ancestors() {
        match fs::read_to_string(candidate.join(FILE)) {
            Ok(text) => return Config::parse(&text, rules).map(Some),
            Err(error) if error.kind() == io::ErrorKind::NotFound => {}
            Err(error) => return Err(format!("{FILE}: {error}")),
        }
        if candidate.join(".git").exists() {
            break;
        }
    }
    Ok(None)
}

fn problem(text: &str, span: &Range<usize>, message: &str) -> String {
    let line = text[..span.start].matches('\n').count() + 1;
    format!("{FILE}:{line}: {message}")
}
