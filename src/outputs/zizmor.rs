//! `.stan/zizmor.yml`, and how lint checks the repo's GitHub workflows.

use std::collections::BTreeMap;

use serde_json::{Value, json};

use crate::config::{Config, Feature};
use crate::files::Output;
use crate::outputs::yaml_file;
use crate::rules::{Enforcement, Rule};
use crate::shell::{pathspecs, with_list};

const PATH: &str = ".stan/zizmor.yml";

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

/// zizmor runs all of its audits unless it is told not to, so this takes every rule and not only the active ones.
pub fn output(config: &Config, rules: &[Rule]) -> Output {
    let active = config.active(rules);
    let is_off = |rule: &&Rule| active.iter().all(|active| active.id != rule.id);
    let off = rules.iter().filter(is_off).flat_map(audits);
    let off: BTreeMap<&str, Value> = off.map(|audit| (audit, json!({ "disable": true }))).collect();
    let is_used = active.iter().any(|rule| audits(rule).next().is_some());
    Output::File {
        path: PATH.to_owned(),
        text: is_used.then(|| yaml_file(&json!({ "rules": off }))),
    }
}

/// CI brings workflows of its own, so with that feature there is always something to check.
pub fn checks(config: &Config, rules: &[&Rule]) -> Vec<Check> {
    let has = |is_wanted: fn(&Enforcement) -> bool| rules.iter().flat_map(|rule| &rule.enforce).any(is_wanted);
    // Each tool would also find its files by itself, but not the same ones as the rest of lint.
    let command = |globs: &[&str], command: &str| {
        let files = pathspecs(globs.iter().copied(), &config.exclude);
        with_list("-lz", &files, &format!("xargs -0 -r {command} < \"$list\""))
    };
    let mut checks = Vec::new();
    if !config.has(Feature::Ci) {
        return checks;
    }
    if has(|part| matches!(part, Enforcement::Actionlint)) {
        checks.push(Check {
            tool: ACTIONLINT,
            name: "actionlint",
            // It would also run shellcheck and pyflakes where they happen to be installed, and read a config of the
            // repo's own that can turn off everything.
            command: command(&WORKFLOWS, "actionlint -shellcheck= -pyflakes= -config-file /dev/null"),
        });
    }
    if has(|part| matches!(part, Enforcement::Zizmor { .. })) {
        let zizmor = format!("zizmor --offline --strict-collection --no-progress --config {PATH}");
        checks.push(Check {
            tool: ZIZMOR,
            name: "zizmor",
            command: command(&files(), &zizmor),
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
