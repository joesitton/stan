//! `.github/dependabot.yml`: monthly updates of the actions that the repo's workflows use.

use crate::config::{Config, Feature};
use crate::files::{MARK, Output};

/// stan's own workflows change with stan. A new release waits a week, in case something is wrong with it.
const TEXT: &str = r#"version: 2
updates:
  - package-ecosystem: github-actions
    directory: /
    exclude-paths: [".github/workflows/stan*.yml"]
    schedule:
      interval: monthly
    cooldown:
      default-days: 7
    commit-message:
      prefix: ci
    groups:
      actions:
        patterns: ["*"]
"#;

pub fn output(config: &Config) -> Output {
    let is_on = config.has(Feature::Dependencies);
    Output::File {
        path: ".github/dependabot.yml".to_owned(),
        text: is_on.then(|| format!("# {MARK}\n{TEXT}")),
    }
}
