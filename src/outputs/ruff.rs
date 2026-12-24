//! `ruff.toml`: how Python is linted and formatted.

use std::collections::{BTreeMap, BTreeSet};

use serde::Serialize;

use crate::config::{Config, Python};
use crate::files::Output;
use crate::outputs::toml_file;
use crate::rules::{Enforcement, Rule};
use crate::values::{Folder, Glob};

pub const PATH: &str = "ruff.toml";

#[derive(Serialize)]
#[serde(rename_all = "kebab-case")]
struct Ruff<'a> {
    line_length: u16,
    target_version: String,
    src: Vec<&'a str>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    extend_exclude: Vec<String>,
    lint: Lint<'a>,
}

#[derive(Serialize)]
#[serde(rename_all = "kebab-case")]
struct Lint<'a> {
    select: BTreeSet<&'a str>,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    per_file_ignores: BTreeMap<String, BTreeSet<&'a str>>,
}

pub fn output(config: &Config, rules: &[&Rule]) -> Output {
    Output::File {
        path: PATH.to_owned(),
        text: config.python().map(|python| settings(config, python, rules)),
    }
}

fn settings(config: &Config, python: &Python, rules: &[&Rule]) -> String {
    let mut per_file_ignores: BTreeMap<String, BTreeSet<&str>> = BTreeMap::new();
    for rule in rules.iter().filter(|rule| codes(rule).next().is_some()) {
        for glob in config.excepted_paths(rule) {
            per_file_ignores.entry(glob.for_ruff()).or_default().extend(codes(rule));
        }
    }
    toml_file(&Ruff {
        line_length: 120,
        target_version: python.version.for_ruff(),
        src: python.source.iter().map(Folder::as_str).collect(),
        extend_exclude: config.exclude.iter().map(Glob::for_ruff).collect(),
        lint: Lint {
            select: rules.iter().flat_map(|rule| codes(rule)).collect(),
            per_file_ignores,
        },
    })
}

fn codes(rule: &Rule) -> impl Iterator<Item = &str> {
    let codes = rule.enforce.iter().filter_map(|enforcement| match enforcement {
        Enforcement::Ruff { codes } => Some(codes),
        Enforcement::AstGrep { .. } => None,
    });
    codes.flatten().map(String::as_str)
}
