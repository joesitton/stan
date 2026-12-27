//! stan's section of `AGENTS.md`. Agents always load it, so it only says which commands to run. Those say the rest.

use crate::config::{Config, Feature};
use crate::files::{Comment, Output};

const TEXT: &str = "## Code rules

- Before you finish, run `mise run format`, `mise run lint`, `mise run typecheck` and `mise run test`.
- Fix what a tool reports. Don't silence the rule or edit a generated file. `mise run stan explain <rule>` gives the reason and examples. When a rule is wrong here, ask the user for an exception in `stan.toml`.
- Then run `mise run stan review --base <branch>`, with the branch that the work started from, and check your change against the rules it lists.
";

pub fn output(config: &Config) -> Output {
    Output::Section {
        path: "AGENTS.md",
        comment: Comment::Html,
        text: config.has(Feature::Agents).then(|| TEXT.to_owned()),
    }
}
