//! `.golangci.yml`: how Go is linted and formatted.

use std::collections::BTreeSet;

use serde_json::{Value, json};
use toml::Table;

use crate::config::{Config, Language};
use crate::files::Output;
use crate::languages::OtherConfigs;
use crate::outputs::yaml_file;
use crate::rules::{Enforcement, Rule};
use crate::values::{BuildTag, Glob};

/// golangci-lint only reads a config in the folder it runs in, which is the root. There, each of these names comes
/// before the managed one.
pub const OTHER_CONFIGS: OtherConfigs = OtherConfigs {
    tool: "golangci-lint",
    has_managed: true,
    root: &[".golangci.json", ".golangci.toml", ".golangci.yaml"],
    below: &[],
};

/// The linters or the formatters that the rules ask for.
#[derive(Default)]
struct Tools<'a> {
    names: BTreeSet<&'a String>,
    settings: Table,
}

impl<'a> Tools<'a> {
    fn add(&mut self, names: &'a [String], settings: &Table) {
        self.names.extend(names);
        self.settings.extend(settings.clone());
    }
}

pub fn output(config: &Config, rules: &[&Rule]) -> Output {
    Output::File {
        path: ".golangci.yml".to_owned(),
        text: config.uses(Language::Go).then(|| yaml_file(&settings(config, rules))),
    }
}

/// Whether a rule needs golangci-lint's formatters.
pub fn is_formatting(rules: &[&Rule]) -> bool {
    let mut parts = rules.iter().flat_map(|rule| &rule.enforce);
    parts.any(|part| matches!(part, Enforcement::GolangciFormat { .. }))
}

/// Every linter starts turned off, and each rule turns on its own.
fn settings(config: &Config, rules: &[&Rule]) -> Value {
    let generated: Vec<String> = config.exclude.iter().map(Glob::for_golangci).collect();
    let mut linters = Tools::default();
    let mut formatters = Tools::default();
    let mut exceptions = Vec::new();
    let mut unformatted = generated.clone();
    for rule in rules {
        let excepted = config.excepted_paths(rule).map(Glob::for_golangci);
        let excepted: Vec<String> = excepted.collect();
        for part in &rule.enforce {
            match part {
                Enforcement::GolangciLint {
                    linters: names,
                    settings,
                } => {
                    linters.add(names, settings);
                    exceptions.extend(excepted.iter().map(|path| json!({ "path": path, "linters": names })));
                }
                Enforcement::GolangciFormat {
                    formatters: names,
                    settings,
                } => {
                    formatters.add(names, settings);
                    unformatted.extend_from_slice(&excepted);
                }
                _ => {}
            }
        }
    }
    let tags: Vec<&str> = config.go.tags.iter().map(BuildTag::as_str).collect();
    // Anyone can write the comment that marks generated code, so only stan.toml says what that is.
    json!({
        "version": "2",
        // A second run waits for the first one, instead of failing.
        "run": { "relative-path-mode": "cfg", "allow-serial-runners": true, "build-tags": tags },
        "linters": {
            "default": "none",
            "enable": linters.names,
            "settings": linters.settings,
            "exclusions": { "generated": "disable", "paths": generated, "rules": exceptions },
        },
        "formatters": {
            "enable": formatters.names,
            "settings": formatters.settings,
            "exclusions": { "generated": "disable", "paths": unformatted },
        },
        // Report everything at once.
        "issues": { "max-issues-per-linter": 0, "max-same-issues": 0, "uniq-by-line": false },
    })
}
