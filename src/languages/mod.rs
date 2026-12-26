//! The languages stan manages: the one place a new language is registered.

mod go;
mod python;
mod rust;
pub mod typescript;

use crate::config::{Config, Language};
use crate::rules::Rule;

/// What a language adds to a repo.
pub struct Toolchain {
    /// What conga calls the language.
    pub conga: &'static str,
    /// Files that conga counts as this language, although stan's rules don't cover them.
    pub conga_skips: &'static [&'static str],
    /// Names mise knows, with the versions stan's rules are tested with.
    pub tools: Vec<(&'static str, &'static str)>,
    /// Caches and build output that git should ignore.
    pub ignored: &'static [&'static str],
    pub other_configs: Vec<OtherConfigs>,
    pub format: Vec<String>,
    /// Each check with a short name.
    pub lint: Vec<(&'static str, String)>,
    pub test: Vec<String>,
    pub typecheck: Vec<String>,
}

/// Names of the config files that a tool would use instead of stan's settings.
pub struct OtherConfigs {
    pub tool: &'static str,
    /// Whether stan writes a config file for the tool, or gives it options.
    pub has_managed: bool,
    /// The names that count in the repo's root.
    pub root: &'static [&'static str],
    /// The names that count in any folder below it.
    pub below: &'static [&'static str],
}

/// The toolchains of the languages a repo uses, for the rules that are on.
pub fn toolchains(config: &Config, rules: &[&Rule]) -> Vec<Toolchain> {
    let python = config.python().map(|python| python::toolchain(python, config, rules));
    let typescript = config
        .typescript()
        .map(|typescript| typescript::toolchain(typescript, config));
    let go = config.uses(Language::Go).then(|| go::toolchain(config, rules));
    let rust = config.uses(Language::Rust).then(|| rust::toolchain(config, rules));
    python.into_iter().chain(typescript).chain(go).chain(rust).collect()
}
