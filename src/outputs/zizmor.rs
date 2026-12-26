//! How lint checks the repo's GitHub workflows, and the settings that `stan lint` hands to zizmor.

use std::collections::BTreeMap;

use serde_json::{Value, json};

use crate::config::{Config, Feature};
use crate::outputs::mise;
use crate::rules::{Enforcement, Rule};
use crate::shell::{pathspecs, with_list};

const WORKFLOWS: [&str; 2] = [".github/workflows/*.yml", ".github/workflows/*.yaml"];
/// What only zizmor reads: actions, and the settings of Dependabot.
const OTHERS: [&str; 4] = [
    "**/action.yml",
    "**/action.yaml",
    ".github/dependabot.yml",
    ".github/dependabot.yaml",
];

/// Under its short name, mise recommends a fork instead.
const ACTIONLINT: (&str, &str) = ("aqua:rhysd/actionlint", "1.7.12");
const ZIZMOR: (&str, &str) = ("zizmor", "1.33.1");

/// A tool with the name and the command of its part of lint.
pub struct Check {
    pub tool: (&'static str, &'static str),
    pub name: &'static str,
    pub command: String,
}

/// The config for zizmor, which reads JSON as YAML. It runs all of its audits unless it is told not to, so this takes
/// every rule and not only the active ones.
pub fn settings(config: &Config, rules: &[Rule]) -> String {
    let active = config.active(rules);
    let is_off = |rule: &&Rule| active.iter().all(|active| active.id != rule.id);
    let off = rules.iter().filter(is_off).flat_map(audits);
    let off: BTreeMap<&str, Value> = off.map(|audit| (audit, json!({ "disable": true }))).collect();
    json!({ "rules": off }).to_string()
}

/// CI brings workflows of its own, so with that feature there is always something to check.
pub fn checks(config: &Config, rules: &[&Rule]) -> Vec<Check> {
    let has = |is_wanted: fn(&Enforcement) -> bool| rules.iter().flat_map(|rule| &rule.enforce).any(is_wanted);
    let mut checks = Vec::new();
    if !config.has(Feature::Ci) {
        return checks;
    }
    if has(|part| matches!(part, Enforcement::Actionlint)) {
        // It would also find its files by itself, but not the same ones as the rest of lint. And it would run shellcheck
        // and pyflakes where they happen to be installed, and read a config of the repo's own that can turn off
        // everything.
        let actionlint = "xargs -0 -r actionlint -shellcheck= -pyflakes= -config-file /dev/null < \"$list\"";
        checks.push(Check {
            tool: ACTIONLINT,
            name: "actionlint",
            command: with_list("-lz", &pathspecs(WORKFLOWS, &config.exclude), actionlint),
        });
    }
    if has(|part| matches!(part, Enforcement::Zizmor { .. })) {
        checks.push(Check {
            tool: ZIZMOR,
            name: "zizmor",
            command: format!("{} lint zizmor", mise::stan(config)),
        });
    }
    checks
}

/// Globs of every file that zizmor reads.
pub fn files() -> Vec<&'static str> {
    [&WORKFLOWS[..], &OTHERS].concat()
}

fn audits(rule: &Rule) -> impl Iterator<Item = &str> {
    let audits = rule.enforce.iter().flat_map(|part| match part {
        Enforcement::Zizmor { audits } => &audits[..],
        _ => &[],
    });
    audits.map(String::as_str)
}
