//! `ruff.toml`: how Python is linted and formatted.

use std::collections::{BTreeMap, BTreeSet};

use serde::Serialize;

use crate::config::{Config, Python};
use crate::files::Output;
use crate::languages::OtherConfigs;
use crate::outputs::toml_file;
use crate::rules::{Enforcement, Rule, enforced};
use crate::values::{Folder, Glob};

pub const PATH: &str = "ruff.toml";

/// Ruff uses the config nearest to each file. In one folder it reads .ruff.toml first, then ruff.toml, then
/// pyproject.toml.
pub const OTHER_CONFIGS: OtherConfigs = OtherConfigs {
    tool: "Ruff",
    has_managed: true,
    root: &[".ruff.toml"],
    below: &[".ruff.toml", PATH, "pyproject.toml"],
};

#[derive(Serialize)]
#[serde(rename_all = "kebab-case")]
struct Ruff<'a> {
    line_length: u16,
    target_version: String,
    src: Vec<&'a str>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    extend_exclude: Vec<String>,
    lint: Lint<'a>,
    #[serde(skip_serializing_if = "Option::is_none")]
    format: Option<Format>,
}

#[derive(Serialize)]
#[serde(rename_all = "kebab-case")]
struct Lint<'a> {
    select: BTreeSet<&'a str>,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    per_file_ignores: BTreeMap<String, BTreeSet<&'a str>>,
    isort: Isort,
}

/// Sort imports by module name alone, whether they start with `import` or `from`.
#[derive(Serialize)]
#[serde(rename_all = "kebab-case")]
struct Isort {
    combine_as_imports: bool,
    force_sort_within_sections: bool,
}

#[derive(Serialize)]
struct Format {
    exclude: Vec<String>,
}

pub fn output(config: &Config, rules: &[&Rule]) -> Output {
    Output::File {
        path: PATH.to_owned(),
        text: config.python().map(|python| settings(config, python, rules)),
    }
}

/// The rule that needs Ruff's formatter.
pub fn format_rule<'r>(rules: &[&'r Rule]) -> Option<&'r Rule> {
    let format = enforced(rules, |part| matches!(part, Enforcement::RuffFormat).then_some(()));
    format.map(|(rule, ())| rule)
}

fn settings(config: &Config, python: &Python, rules: &[&Rule]) -> String {
    let mut per_file_ignores: BTreeMap<String, BTreeSet<&str>> = BTreeMap::new();
    for rule in rules.iter().filter(|rule| codes(rule).next().is_some()) {
        for glob in config.excepted_paths(rule) {
            per_file_ignores.entry(glob.for_ruff()).or_default().extend(codes(rule));
        }
    }
    let format = format_rule(rules).map(|rule| {
        // Ruff would also format the Python in Markdown, such as the bad examples in the repo's own rules.
        let mut exclude = vec!["**/*.md".to_owned()];
        exclude.extend(config.excepted_paths(rule).map(Glob::for_ruff));
        Format { exclude }
    });
    toml_file(&Ruff {
        line_length: 120,
        target_version: python.version.for_ruff(),
        src: python.source.iter().map(Folder::as_str).collect(),
        extend_exclude: config.exclude.iter().map(Glob::for_ruff).collect(),
        lint: Lint {
            select: rules.iter().flat_map(|rule| codes(rule)).collect(),
            per_file_ignores,
            isort: Isort {
                combine_as_imports: true,
                force_sort_within_sections: true,
            },
        },
        format,
    })
}

fn codes(rule: &Rule) -> impl Iterator<Item = &str> {
    rule.enforce.iter().flat_map(Enforcement::codes).map(String::as_str)
}
