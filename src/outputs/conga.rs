//! `conga.toml`: which files must have their declarations in order.

use std::collections::BTreeMap;

use serde::Serialize;

use crate::config::Config;
use crate::files::Output;
use crate::languages::{OtherConfigs, toolchains};
use crate::outputs::toml_file;
use crate::rules::{Enforcement, Rule, enforced};
use crate::values::Glob;

pub const PATH: &str = "conga.toml";
pub const TOOL: (&str, &str) = ("github:joesitton/conga", "0.1.0");

/// conga uses the config nearest to each file. In one folder it reads conga.toml before pyproject.toml.
pub const OTHER_CONFIGS: OtherConfigs = OtherConfigs {
    tool: "conga",
    has_managed: true,
    root: &[],
    below: &[PATH, "pyproject.toml"],
};

/// Every language conga checks unless it is told not to.
const LANGUAGES: [&str; 4] = ["go", "javascript", "python", "rust"];

#[derive(Serialize)]
struct Conga<'a> {
    #[serde(skip_serializing_if = "Vec::is_empty")]
    exclude: Vec<&'a str>,
    /// The languages that stan doesn't manage in this repo.
    #[serde(flatten)]
    unmanaged: BTreeMap<&'static str, NoRules>,
}

#[derive(Serialize)]
struct NoRules {
    rules: [&'static str; 0],
}

pub fn output(config: &Config, rules: &[&Rule]) -> Output {
    Output::File {
        path: PATH.to_owned(),
        text: rule(config, rules).map(|rule| settings(config, rules, rule)),
    }
}

/// The rule that needs conga. None as well when the repo has no language for it to check.
pub fn rule<'r>(config: &Config, rules: &[&'r Rule]) -> Option<&'r Rule> {
    let conga = enforced(rules, |part| matches!(part, Enforcement::Conga).then_some(()));
    let has_language = !toolchains(config, rules).is_empty();
    conga.map(|(rule, ())| rule).filter(|_| has_language)
}

/// The command that starts conga.
pub fn command(config: &Config) -> &str {
    let own = config.own_build.conga.as_ref();
    own.map_or("conga", |command| command.get_ref())
}

fn settings(config: &Config, rules: &[&Rule], rule: &Rule) -> String {
    let toolchains = toolchains(config, rules);
    let is_managed = |name: &str| toolchains.iter().any(|toolchain| toolchain.conga == name);
    let unmanaged = LANGUAGES.into_iter().filter(|name| !is_managed(name));
    let not_covered = toolchains.iter().flat_map(|toolchain| toolchain.conga_skips);
    let skipped = config.skipped_paths(rule).map(Glob::as_str);
    toml_file(&Conga {
        exclude: skipped.chain(not_covered.copied()).collect(),
        unmanaged: unmanaged.map(|name| (name, NoRules { rules: [] })).collect(),
    })
}
