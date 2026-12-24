//! The languages stan manages: the one place a new language is registered.

mod python;

use crate::config::Config;

/// What a language adds to a repo.
pub struct Toolchain {
    /// Names mise knows, with the versions stan's rules are tested with.
    pub tools: &'static [(&'static str, &'static str)],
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

/// The toolchains of the languages a repo uses.
pub fn toolchains(config: &Config) -> Vec<Toolchain> {
    let python = config.python().map(|python| python::toolchain(python, &config.exclude));
    python.into_iter().collect()
}
