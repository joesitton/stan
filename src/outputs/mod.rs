//! The files stan generates, with one module for each.

mod agents;
pub mod ast_grep;
mod betterleaks;
pub mod biome;
pub mod clippy;
mod committed;
pub mod conga;
mod dependabot;
mod gitignore;
pub mod golangci;
mod lefthook;
pub mod mise;
mod releases;
pub mod ruff;
pub mod rustfmt;
pub mod tsconfig;
mod workflows;
pub mod zizmor;

use serde::Serialize;

use crate::config::Repo;
use crate::files::{MARK, Output};
use crate::rules::Rule;

/// The pages of a style guide that an older stan wrote to `docs/style/`.
const OLD_GUIDE: [&str; 8] = ["cli", "docs", "github", "go", "python", "rust", "shared", "typescript"];

/// Every file a repo should have, and those it no longer needs.
pub fn all(repo: &Repo, rules: &[Rule]) -> Result<Vec<Output>, String> {
    let config = &repo.config;
    let active = config.active(rules);
    let mut outputs = releases::outputs(repo)?;
    outputs.extend(workflows::outputs(config, &active));
    outputs.push(agents::output(config));
    outputs.push(biome::output(config, &active));
    outputs.push(clippy::output(config, &active));
    outputs.push(committed::output(&active));
    outputs.push(conga::output(config, &active));
    outputs.push(dependabot::output(repo)?);
    outputs.push(gitignore::output(config, &active));
    outputs.push(golangci::output(config, &active));
    outputs.push(lefthook::output(config, &active));
    outputs.push(mise::output(config, &active));
    outputs.push(ruff::output(config, &active));
    outputs.push(rustfmt::output(&active));
    outputs.push(tsconfig::output(&active));
    outputs.push(ast_grep::old_output());
    outputs.extend(OLD_GUIDE.map(|page| Output::File {
        path: format!("docs/style/{page}.md"),
        text: None,
    }));
    Ok(outputs)
}

/// The lines of a script, moved to the right to be part of a YAML file.
fn block(script: &str, columns: usize) -> String {
    let lines = script.lines();
    lines.map(|line| format!("{:columns$}{line}\n", "")).collect()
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
