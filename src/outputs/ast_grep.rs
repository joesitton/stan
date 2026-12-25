//! `sgconfig.yml` and `.stan/ast-grep/`: the custom rules.

use serde::Serialize;

use crate::config::Config;
use crate::files::{MARK, Output};
use crate::rules::{Enforcement, Rule};
use crate::values::Glob;

pub const TOOL: (&str, &str) = ("ast-grep", "0.51.4");

/// Every custom rule has its own file, in the same folders as the rules built into stan.
pub const FOLDER: &str = ".stan/ast-grep/";

pub fn outputs(config: &Config, rules: &[&Rule]) -> Vec<Output> {
    let parts = rules
        .iter()
        .flat_map(|rule| config.parts(rule).map(move |part| (rule, part)));
    let files = parts.filter_map(|(rule, part)| rule_file(config, rule, part));
    let mut outputs: Vec<Output> = files.collect();
    let text = (!outputs.is_empty()).then(|| format!("# {MARK}\nruleDirs: [\"{FOLDER}\"]\n"));
    outputs.push(Output::File {
        path: "sgconfig.yml".to_owned(),
        text,
    });
    outputs
}

/// Whether any rule needs ast-grep.
pub fn is_used(config: &Config, rules: &[&Rule]) -> bool {
    let mut parts = rules.iter().flat_map(|rule| config.parts(rule));
    parts.any(|part| matches!(part, Enforcement::AstGrep { .. }))
}

fn rule_file(config: &Config, rule: &Rule, part: &Enforcement) -> Option<Output> {
    let Enforcement::AstGrep {
        language,
        rule: matcher,
        utils,
        fix,
    } = part
    else {
        return None;
    };
    let id = rule.ast_grep_id(*language);
    let language = language.map_or(rule.folder(), |language| language.name());
    let ignores: Vec<&str> = config.skipped_paths(rule).map(Glob::as_str).collect();
    let mut text = format!(
        "# {MARK}\nid: {id}\nlanguage: {language}\nseverity: error\nmessage: {}\nnote: {}\nfiles: {}\n",
        json(fix),
        json(&format!("{}#{}", rule.guide(), rule.name())),
        json(&rule.applies),
    );
    if !ignores.is_empty() {
        text += &format!("ignores: {}\n", json(&ignores));
    }
    if !utils.is_empty() {
        text += &format!("utils: {}\n", json_block(utils));
    }
    text += &format!("rule: {}\n", json_block(matcher));
    Some(Output::File {
        path: format!("{FOLDER}{}/{id}.yml", rule.folder()),
        text: Some(text),
    })
}

/// YAML reads JSON as it is, so this quotes whatever YAML would treat as special.
fn json(value: &(impl Serialize + ?Sized)) -> String {
    serde_json::to_string(value).expect("a rule is valid JSON")
}

/// JSON over several lines. YAML wants the ones after the first to be indented.
fn json_block(value: &impl Serialize) -> String {
    let text = serde_json::to_string_pretty(value).expect("a rule is valid JSON");
    text.replace('\n', "\n  ")
}
