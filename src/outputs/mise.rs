//! `.config/mise/conf.d/stan.toml`: tool versions, and the commands every repo has.

use std::collections::BTreeMap;
use std::ops::Not;

use serde::Serialize;

use crate::config::Config;
use crate::files::Output;
use crate::languages::{Toolchain, toolchains};
use crate::outputs::{ast_grep, toml_file};
use crate::rules::Rule;

pub const PATH: &str = ".config/mise/conf.d/stan.toml";

#[derive(Serialize)]
pub struct Mise {
    pub tools: BTreeMap<&'static str, &'static str>,
    pub tasks: BTreeMap<String, Task>,
}

#[derive(Serialize)]
pub struct Task {
    #[serde(skip_serializing_if = "Option::is_none")]
    description: Option<&'static str>,
    /// Leave it out of mise's list of commands.
    #[serde(skip_serializing_if = "Not::not")]
    hide: bool,
    run: Vec<String>,
}

impl Task {
    fn new(description: &'static str, run: Vec<String>) -> Self {
        Self {
            description: Some(description),
            hide: false,
            run,
        }
    }

    /// A command that only another one runs.
    fn part(command: String) -> Self {
        Self {
            description: None,
            hide: true,
            run: vec![command],
        }
    }
}

pub fn output(config: &Config, rules: &[&Rule]) -> Output {
    Output::File {
        path: PATH.to_owned(),
        text: Some(toml_file(&settings(config, rules))),
    }
}

pub fn settings(config: &Config, rules: &[&Rule]) -> Mise {
    let toolchains = toolchains(config);
    let all = |commands: fn(&Toolchain) -> &Vec<String>| -> Vec<String> {
        toolchains.iter().flat_map(commands).cloned().collect()
    };
    let or_own = |own: &Option<String>, commands| own.clone().map_or_else(|| all(commands), |own| vec![own]);

    let stans = toolchains.iter().flat_map(|toolchain| toolchain.tools);
    let mut tools: BTreeMap<_, _> = stans.copied().collect();
    if ast_grep::is_used(rules) {
        tools.extend([ast_grep::TOOL]);
    }

    let format = all(|toolchain| &toolchain.format);
    let lint = lint_parts(config, rules, &toolchains);
    let test = or_own(&config.commands.test, |toolchain| &toolchain.test);
    let typecheck = or_own(&config.commands.typecheck, |toolchain| &toolchain.typecheck);
    let mut tasks = BTreeMap::from([
        ("format".to_owned(), Task::new("Fix and format the code", format)),
        ("lint".to_owned(), Task::new("Run every lint check", run_all(&lint))),
        ("test".to_owned(), Task::new("Run the tests", test)),
        ("typecheck".to_owned(), Task::new("Check the types", typecheck)),
    ]);
    tasks.extend(lint.into_iter().map(|(name, command)| (name, Task::part(command))));
    Mise { tools, tasks }
}

/// Every lint check in order, each with the name of its own command.
fn lint_parts(config: &Config, rules: &[&Rule], toolchains: &[Toolchain]) -> Vec<(String, String)> {
    let part = |name: &str, command: &str| (format!("lint:{name}"), command.to_owned());
    let stans = toolchains.iter().flat_map(|toolchain| &toolchain.lint);
    let mut parts: Vec<_> = stans.map(|(name, command)| part(name, command)).collect();
    if ast_grep::is_used(rules) {
        // An ignore comment has to name the rules it is about.
        parts.push(part("ast-grep", "ast-grep scan --error=no-suppress-all"));
    }
    for (index, command) in config.commands.lint_extra.iter().enumerate() {
        parts.push(part(&format!("extra-{}", index + 1), command));
    }
    parts
}

/// Run every part, also after one fails, so that a single run shows all there is to fix. One job at a time keeps them
/// in order, because an extra command may need what the one before it made.
fn run_all(parts: &[(String, String)]) -> Vec<String> {
    // Without a name, mise would ask which command to run.
    if parts.is_empty() {
        return Vec::new();
    }
    let names: Vec<&str> = parts.iter().map(|(name, _)| name.as_str()).collect();
    vec![format!(
        "mise run --jobs 1 --continue-on-error --output keep-order {}",
        names.join(" ::: ")
    )]
}
