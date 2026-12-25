//! The languages stan manages: the one place a new language is registered.

mod python;

use crate::config::Config;
use crate::rules::Rule;

/// What a language adds to a repo.
pub struct Toolchain {
    /// What conga calls the language.
    pub conga: &'static str,
    /// Names mise knows, with the versions stan's rules are tested with.
    pub tools: Vec<(&'static str, &'static str)>,
    /// Names of the files the lint tools check, such as *.py.
    pub files: &'static [&'static str],
    /// Caches and build output that git should ignore.
    pub ignored: &'static [&'static str],
    pub format: Vec<String>,
    /// Each check with a short name.
    pub lint: Vec<(&'static str, String)>,
    pub test: Vec<String>,
    pub typecheck: Vec<String>,
}

/// The toolchains of the languages a repo uses, for the rules that are on.
pub fn toolchains(config: &Config, rules: &[&Rule]) -> Vec<Toolchain> {
    let python = config.python().map(|python| python::toolchain(python, config, rules));
    python.into_iter().collect()
}
