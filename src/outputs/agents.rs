//! stan's section of `AGENTS.md`. Agents always load it, so it only holds what they need before a tool can tell them.

use crate::config::{Config, Feature};
use crate::files::{Comment, Output};
use crate::rules::{Rule, Tier};

const COMMANDS: &str = "## Code rules

- Before you finish, run `mise run format`, `mise run lint`, `mise run typecheck` and `mise run test`.
- Fix the code that a tool reports. Don't silence the rule, and don't edit a generated file. When a rule is wrong here, ask the user for an exception in `stan.toml`.
- `docs/style/` explains every rule, and so does `stan explain <rule>`.
- `stan review --base <branch>` lists the rules to judge a change by. Name the branch that the work started from.
";

pub fn output(config: &Config, rules: &[&Rule]) -> Output {
    Output::Section {
        path: "AGENTS.md",
        comment: Comment::Html,
        text: config.has(Feature::Agents).then(|| text(config, rules)),
    }
}

fn text(config: &Config, rules: &[&Rule]) -> String {
    let is_judged = |rule: &&&Rule| {
        let mut parts = config.parts(rule);
        matches!(rule.tier, Tier::Core) && parts.any(|part| part.question().is_some())
    };
    let judged = rules.iter().filter(is_judged);
    let judged: String = judged
        .map(|rule| format!("- {} (`{}`)\n", rule.title, rule.id))
        .collect();
    if judged.is_empty() {
        return COMMANDS.to_owned();
    }
    format!("{COMMANDS}\nNo tool fully checks these rules, so keep to them yourself:\n\n{judged}")
}
