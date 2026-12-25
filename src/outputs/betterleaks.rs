//! The search for secrets, which the hooks and CI both run. betterleaks reads git's own diff, so it needs no config, and
//! it never looks for one by itself.

use crate::config::Config;
use crate::rules::{Enforcement, Rule, enforced};
use crate::shell::pathspecs;

pub const TOOL: (&str, &str) = ("betterleaks", "2.0.3");

/// A script that looks for secrets in the changes a git command prints. None when no rule asks for it.
pub fn script(config: &Config, rules: &[&Rule], git: &str) -> Option<String> {
    let (rule, ()) = enforced(rules, |part| matches!(part, Enforcement::Betterleaks).then_some(()))?;
    // What stan.toml excludes from the other tools is searched too, because a secret in generated code also leaks.
    let paths = pathspecs(["**"], config.excepted_paths(rule));
    // A teammate's own git settings could change the form of the diff, which betterleaks would then not recognize. And
    // git only says that a file differs when it takes it for binary, or when .gitattributes tells it to.
    let form = "--text --no-textconv --no-ext-diff --no-color --src-prefix=a/ --dst-prefix=b/";
    let options = "--git-diff --redact --no-banner --no-allow-signatures --log-level error";
    // A pipe would hide that git failed.
    Some(format!(
        r#"set -e
diff=$(mktemp)
trap 'rm -f "$diff"' EXIT
{git} {form} -- {paths} > "$diff"
mise exec betterleaks -- betterleaks stdin {options} < "$diff"
"#
    ))
}
