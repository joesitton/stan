//! `.github/dependabot.yml`: monthly updates of the actions that the repo's workflows use.

use std::path::Path;

use crate::config::{Feature, Repo};
use crate::files::{MARK, Output};
use crate::git;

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

/// Where Dependabot looks for actions.
const PLACES: [&str; 4] = [
    ".github/workflows/*.yml",
    ".github/workflows/*.yaml",
    "action.yml",
    "action.yaml",
];

pub fn output(repo: &Repo) -> Result<Output, String> {
    let is_needed = repo.config.has(Feature::Dependencies) && has_own_actions(&repo.root)?;
    Ok(Output::File {
        path: ".github/dependabot.yml".to_owned(),
        text: is_needed.then(|| format!("# {MARK}\n{TEXT}")),
    })
}

/// Whether anything is left for Dependabot without stan's own workflows. Its run fails when nothing is.
fn has_own_actions(root: &Path) -> Result<bool, String> {
    let is_excluded = |path: &String| path.starts_with(".github/workflows/stan") && path.ends_with(".yml");
    let files = git::own_files(root, PLACES, [])?;
    Ok(!files.iter().all(is_excluded))
}
