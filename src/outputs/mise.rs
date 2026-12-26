//! `.config/mise/conf.d/stan.toml`: tool versions, and the commands every repo has.

use std::collections::BTreeMap;
use std::ops::Not;

use serde::Serialize;

use crate::config::{Config, Feature};
use crate::files::Output;
use crate::languages::{Toolchain, toolchains};
use crate::outputs::zizmor::{self, Check};
use crate::outputs::{ast_grep, betterleaks, committed, conga, lefthook, releases, toml_file};
use crate::rules::{Enforcement, Rule};
use crate::shell::{pathspecs, quoted};

pub const PATH: &str = ".config/mise/conf.d/stan.toml";

/// Lint has to use the stan that wrote the repo's files.
const STAN: (&str, &str) = ("github:joesitton/stan", env!("CARGO_PKG_VERSION"));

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

/// The command that starts stan in one of mise's commands.
pub fn stan(config: &Config) -> &str {
    let own = config.own_build.stan.as_ref();
    own.map_or("stan", |command| command.get_ref())
}

/// The command that checks for drift, in the hooks and in CI. Not every teammate has stan, so mise gets the version that
/// wrote the repo's files.
pub fn drift(config: &Config) -> String {
    match &config.own_build.stan {
        Some(command) => format!("{} check", command.get_ref()),
        None => format!("mise exec {}@{} -- stan check", STAN.0, STAN.1),
    }
}

pub fn settings(config: &Config, rules: &[&Rule]) -> Mise {
    let toolchains = toolchains(config, rules);
    let all = |commands: fn(&Toolchain) -> &Vec<String>| -> Vec<String> {
        toolchains.iter().flat_map(commands).cloned().collect()
    };
    let or_own = |own: &Option<String>, commands| own.clone().map_or_else(|| all(commands), |own| vec![own]);

    let stans = toolchains.iter().flat_map(|toolchain| &toolchain.tools);
    let mut tools: BTreeMap<_, _> = stans.copied().collect();
    let mut format = Vec::new();
    if ast_grep::is_used(config, rules) {
        tools.extend([ast_grep::TOOL]);
    }
    if conga::rule(config, rules).is_some() {
        tools.extend(config.own_build.conga.is_none().then_some(conga::TOOL));
        // 1 means that some files need a fix by hand, which lint reports. The formatters after it tidy the moved code.
        format.push(format!("{} --fix . || test $? -eq 1", conga::command(config)));
    }
    let checks = zizmor::checks(config, rules);
    tools.extend(checks.iter().map(|check| check.tool));
    // Lint calls stan for these. A repo that builds stan itself uses that one.
    let has_own_rules = rules.iter().any(|rule| rule.is_custom);
    let needs_stan = has_own_rules || ["ast-grep", "zizmor"].iter().any(|name| tools.contains_key(name));
    tools.extend((needs_stan && config.own_build.stan.is_none()).then_some(STAN));
    let mut parts = rules.iter().flat_map(|rule| &rule.enforce);
    let finds_secrets = parts.any(|part| matches!(part, Enforcement::Betterleaks));
    tools.extend(finds_secrets.then_some(betterleaks::TOOL));
    tools.extend(committed::rule(rules).map(|_| committed::TOOL));
    let has_hooks = config.has(Feature::Hooks);
    tools.extend(has_hooks.then_some(lefthook::TOOL));

    format.extend(all(|toolchain| &toolchain.format));
    let lint = lint_parts(config, rules, &toolchains, &checks);
    let test = or_own(&config.commands.test, |toolchain| &toolchain.test);
    let typecheck = or_own(&config.commands.typecheck, |toolchain| &toolchain.typecheck);
    let mut tasks = BTreeMap::from([
        ("format".to_owned(), Task::new("Fix and format the code", format)),
        ("lint".to_owned(), Task::new("Run every lint check", run_all(&lint))),
        ("test".to_owned(), Task::new("Run the tests", test)),
        ("typecheck".to_owned(), Task::new("Check the types", typecheck)),
    ]);
    if has_hooks {
        let install = Task::new("Install the git hooks", vec!["lefthook install".to_owned()]);
        tasks.insert("setup".to_owned(), install);
    }
    if let Some(binary) = config.release() {
        let package = vec![releases::package(binary.get_ref())];
        let package = Task::new("Build a release archive and its checksum in dist", package);
        tasks.insert("package".to_owned(), package);
    }
    tasks.extend(lint.into_iter().map(|(name, command)| (name, Task::part(command))));
    Mise { tools, tasks }
}

/// Every lint check in order, each with the name of its own command.
fn lint_parts(config: &Config, rules: &[&Rule], toolchains: &[Toolchain], checks: &[Check]) -> Vec<(String, String)> {
    let part = |name: &str, command: &str| (format!("lint:{name}"), command.to_owned());
    let stans = toolchains.iter().flat_map(|toolchain| &toolchain.lint);
    let mut parts: Vec<_> = stans.map(|(name, command)| part(name, command)).collect();
    if ast_grep::is_used(config, rules) {
        parts.push(part("ast-grep", &format!("{} lint ast-grep", stan(config))));
    }
    if rules.iter().any(|rule| rule.is_custom) {
        parts.push(part("own-rules", &format!("{} test", stan(config))));
    }
    if conga::rule(config, rules).is_some() {
        parts.push(part("conga", &format!("{} .", conga::command(config))));
    }
    parts.extend(checks.iter().map(|check| part(check.name, &check.command)));
    for rule in rules {
        for enforcement in config.parts(rule) {
            if let Enforcement::GitGrep { language, regex, fix } = enforcement {
                let name = format!("git-grep-{}", rule.part_name(*language));
                let files = pathspecs(rule.globs(*language), config.skipped_paths(rule));
                parts.push(part(&name, &git_grep(&files, regex, fix)));
            }
        }
    }
    for (index, command) in config.commands.lint_extra.iter().enumerate() {
        parts.push(part(&format!("extra-{}", index + 1), command));
    }
    parts
}

/// Fail when a file contains something. git grep exits with 1 when it finds nothing, and with a higher code when it
/// can't search, which has to fail too.
fn git_grep(files: &str, regex: &str, fix: &str) -> String {
    format!(
        "if git grep --untracked -nE {} -- {files}; then echo {}; exit 1; else test $? -eq 1; fi",
        quoted(regex),
        quoted(fix)
    )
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
