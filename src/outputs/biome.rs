//! `biome.jsonc`: how TypeScript is linted and formatted.

use serde_json::{Value, json};

use crate::config::{Config, Language};
use crate::files::Output;
use crate::languages::OtherConfigs;
use crate::outputs::json_file;
use crate::rules::{Enforcement, Rule};
use crate::values::Glob;

const PATH: &str = "biome.jsonc";

/// Biome uses the config nearest to each file. In one folder it reads biome.json first, then the managed name.
pub const OTHER_CONFIGS: OtherConfigs = OtherConfigs {
    tool: "Biome",
    has_managed: true,
    root: &["biome.json"],
    below: &["biome.json", PATH, ".biome.json", ".biome.jsonc"],
};

pub fn output(config: &Config, rules: &[&Rule]) -> Output {
    Output::File {
        path: PATH.to_owned(),
        text: config.typescript().map(|_| json_file(&settings(config, rules))),
    }
}

/// Everything starts turned off, and each rule turns on its own part.
fn settings(config: &Config, rules: &[&Rule]) -> Value {
    let files = Language::Typescript.files().iter().map(|name| format!("**/{name}"));
    let generated = config.exclude.iter().map(|glob| format!("!{}", glob.for_biome()));
    let mut settings = json!({
        "root": true,
        "vcs": { "enabled": true, "clientKind": "git", "useIgnoreFile": true },
        "files": { "includes": files.chain(generated).collect::<Vec<_>>() },
        "formatter": { "indentStyle": "space", "indentWidth": 2, "lineWidth": 120 },
        "javascript": { "formatter": { "quoteStyle": "double", "semicolons": "asNeeded" } },
        // Biome always checks its own config too, whatever the files above say, and would lay it out differently.
        "json": { "formatter": { "enabled": false } },
        "linter": { "rules": { "preset": "none" } },
    });
    merge(&mut settings, format_settings(false));

    // The recommended set turns off the rules it leaves out, so it comes before the parts that turn those on.
    let parts = rules
        .iter()
        .flat_map(|rule| rule.enforce.iter().map(move |part| (rule, part)));
    let is_recommended = |(_, part): &(&&Rule, &Enforcement)| matches!(part, Enforcement::BiomeRecommended { .. });
    let (recommended, named): (Vec<_>, Vec<_>) = parts.partition(is_recommended);

    let mut overrides = Vec::new();
    for (rule, part) in recommended.into_iter().chain(named) {
        if let Some(on) = part_settings(part, true) {
            merge(&mut settings, on);
        }
        let paths: Vec<&str> = config.excepted_paths(rule).map(Glob::as_str).collect();
        if let Some(mut off) = part_settings(part, false).filter(|_| !paths.is_empty()) {
            off["includes"] = json!(paths);
            overrides.push(off);
        }
    }
    if !overrides.is_empty() {
        settings["overrides"] = Value::Array(overrides);
    }
    settings
}

/// Add settings to others, one key at a time. The added ones win.
fn merge(settings: &mut Value, added: Value) {
    match (settings, added) {
        (Value::Object(settings), Value::Object(added)) => {
            for (key, value) in added {
                merge(settings.entry(key).or_insert(Value::Null), value);
            }
        }
        (settings, added) => *settings = added,
    }
}

fn format_settings(is_on: bool) -> Value {
    let imports = if is_on { "on" } else { "off" };
    json!({
        "formatter": { "enabled": is_on },
        "assist": { "actions": { "source": { "organizeImports": imports } } },
    })
}

/// What turns a part of a rule on or off. None when it isn't Biome's.
fn part_settings(part: &Enforcement, is_on: bool) -> Option<Value> {
    let rules = match part {
        Enforcement::BiomeFormat => return Some(format_settings(is_on)),
        Enforcement::Biome { rules, options } => {
            let level = match (is_on, options.is_empty()) {
                (true, true) => json!("error"),
                (true, false) => json!({ "level": "error", "options": options }),
                (false, _) => json!("off"),
            };
            by_group(rules, &level)
        }
        Enforcement::BiomeRecommended { except } if is_on => {
            let mut rules = by_group(except, &json!("off"));
            rules["preset"] = json!("recommended");
            rules
        }
        // This leaves on the rules that other parts name.
        Enforcement::BiomeRecommended { .. } => json!({ "preset": "none" }),
        _ => return None,
    };
    Some(json!({ "linter": { "rules": rules } }))
}

/// Rules with the same level, as Biome nests them: by group, then by name.
fn by_group(rules: &[String], level: &Value) -> Value {
    let mut groups = json!({});
    for rule in rules {
        let (group, name) = rule.split_once('/').expect("a Biome rule is named with its group");
        groups[group][name] = level.clone();
    }
    groups
}
