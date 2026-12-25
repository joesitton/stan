//! `lefthook.yml`: what git runs before a commit and before a push.

use crate::config::{Config, Feature};
use crate::files::{MARK, Output};
use crate::outputs::{betterleaks, block, committed};
use crate::rules::Rule;
use crate::values::Version;

pub const TOOL: (&str, &str) = ("lefthook", "2.3.3");

/// lefthook adds this file to the managed one. It is for one person, so git shouldn't track it.
pub const PERSONAL: &str = "lefthook-local.yml";

/// A teammate can do without stan. Another version would ask for files of its own, so only the same one checks.
const DRIFT: &str = r#"if ! command -v stan > /dev/null; then
  echo "stan isn't installed, so this doesn't check for drift."
elif test "$(stan --version)" != "stan VERSION"; then
  echo "This repo uses stan VERSION, not $(stan --version), so this doesn't check for drift."
else
  stan check
fi
"#;

pub fn output(config: &Config, rules: &[&Rule]) -> Output {
    Output::File {
        path: "lefthook.yml".to_owned(),
        text: config.has(Feature::Hooks).then(|| text(config, rules)),
    }
}

fn text(config: &Config, rules: &[&Rule]) -> String {
    let secrets = betterleaks::script(config, rules, "git diff --cached");
    let secrets = secrets.map_or_else(String::new, |script| job("secrets", &script));
    let drift = match &config.own_build.stan {
        Some(command) => format!("{} check\n", command.get_ref()),
        None => DRIFT.replace("VERSION", &Version::current().to_string()),
    };
    let drift = job("drift", &drift);
    // git writes the message of a merge itself, without a type.
    let message = "\ncommit-msg:\n  jobs:\n    - name: message\n      skip: [merge]\n      run: mise exec committed -- committed --commit-file {1}\n";
    let message = if committed::rule(rules).is_some() { message } else { "" };
    let version = TOOL.1;
    let own = "unset $(git rev-parse --local-env-vars) && mise run";
    format!(
        "# {MARK}
# `mise run setup` installs these hooks. `git commit --no-verify` and `git push --no-verify` skip them.
min_version: {version}
assert_lefthook_installed: true
lefthook: mise exec lefthook -- lefthook

# git tells a hook which repo it runs in. Without the unset, a test that makes a repo of its own could change this one.
pre-commit:
  jobs:
    - name: lint
      run: {own} lint
{secrets}{drift}{message}
pre-push:
  jobs:
    - name: typecheck
      run: {own} typecheck
    - name: test
      run: {own} test
"
    )
}

fn job(name: &str, script: &str) -> String {
    format!("    - name: {name}\n      run: |\n{}", block(script, 8))
}
