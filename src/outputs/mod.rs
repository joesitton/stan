//! The files stan generates, with one module for each.

pub mod ast_grep;
pub mod biome;
pub mod conga;
mod gitignore;
pub mod golangci;
pub mod mise;
pub mod ruff;
pub mod tsconfig;

use serde::Serialize;

use crate::config::Config;
use crate::files::{MARK, Output};
use crate::rules::Rule;

/// Every file a repo should have, and those it no longer needs.
pub fn all(config: &Config, rules: &[Rule]) -> Vec<Output> {
    let rules = config.active(rules);
    let mut outputs = ast_grep::outputs(config, &rules);
    outputs.push(biome::output(config, &rules));
    outputs.push(conga::output(config, &rules));
    outputs.push(gitignore::output(config, &rules));
    outputs.push(golangci::output(config, &rules));
    outputs.push(mise::output(config, &rules));
    outputs.push(ruff::output(config, &rules));
    outputs.push(tsconfig::output(&rules));
    outputs
}

fn toml_file(value: &impl Serialize) -> String {
    let text = toml::to_string_pretty(value).expect("generated settings are valid TOML");
    format!("# {MARK}\n{text}")
}

/// JSON with a comment, which the tools that read these files allow.
fn json_file(value: &impl Serialize) -> String {
    format!("// {MARK}\n{}\n", json(value))
}

fn json(value: &impl Serialize) -> String {
    serde_json::to_string_pretty(value).expect("generated settings are valid JSON")
}

/// YAML reads JSON as it is.
fn yaml_file(value: &impl Serialize) -> String {
    format!("# {MARK}\n{}\n", json(value))
}
