//! `sgconfig.yml` and `.stan/ast-grep/`: the custom rules.

use crate::config::Config;
use crate::files::{MARK, Output};
use crate::rules::{Enforcement, Rule};
use crate::values::Glob;

pub const TOOL: (&str, &str) = ("ast-grep", "0.51.4");

/// One file per rule, in a folder per language.
pub const FOLDER: &str = ".stan/ast-grep/";

pub fn outputs(config: &Config, rules: &[&Rule]) -> Vec<Output> {
    let mut outputs: Vec<Output> = rules.iter().filter_map(|rule| rule_file(config, rule)).collect();
    let text = (!outputs.is_empty()).then(|| format!("# {MARK}\nruleDirs: [\"{FOLDER}\"]\n"));
    outputs.push(Output::File {
        path: "sgconfig.yml".to_owned(),
        text,
    });
    outputs
}

/// Whether any rule needs ast-grep.
pub fn is_used(rules: &[&Rule]) -> bool {
    let mut enforcements = rules.iter().flat_map(|rule| &rule.enforce);
    enforcements.any(|enforcement| matches!(enforcement, Enforcement::AstGrep { .. }))
}

fn rule_file(config: &Config, rule: &Rule) -> Option<Output> {
    let (patterns, fix) = rule.enforce.iter().find_map(|enforcement| match enforcement {
        Enforcement::AstGrep { patterns, fix } => Some((patterns, fix)),
        Enforcement::Ruff { .. } => None,
    })?;
    let ignores: Vec<&str> = config
        .exclude
        .iter()
        .chain(config.excepted_paths(rule))
        .map(Glob::as_str)
        .collect();
    let mut text = format!(
        "# {MARK}\nid: {}\nlanguage: {}\nseverity: error\nmessage: {}\nnote: {}\nfiles: {}\n",
        rule.name(),
        rule.folder(),
        json(fix),
        json(&format!("{}#{}", rule.guide(), rule.name())),
        json(&rule.applies),
    );
    if !ignores.is_empty() {
        text += &format!("ignores: {}\n", json(&ignores));
    }
    text += "rule:\n  any:\n";
    for pattern in patterns {
        text += &format!("    - pattern: {}\n", json(pattern));
    }
    Some(Output::File {
        path: format!("{FOLDER}{}.yml", rule.id),
        text: Some(text),
    })
}

/// YAML reads JSON as it is, so this quotes whatever YAML would treat as special.
fn json(value: &(impl serde::Serialize + ?Sized)) -> String {
    serde_json::to_string(value).expect("strings are valid JSON")
}
