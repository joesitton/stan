//! What can be wrong with a repo, and how to fix it.

use serde::Serialize;

use crate::config;
use crate::files::{Action, Change};

#[derive(Serialize)]
pub struct Problem {
    pub kind: Kind,
    /// Relative to the repo's root, or a page on GitHub.
    pub path: String,
    pub message: String,
    pub fix: String,
}

#[derive(Clone, Copy, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Kind {
    Missing,
    Changed,
    /// stan generates a file at this path, but didn't write the one that is there.
    Unmanaged,
    Unneeded,
    OldVersion,
    ExtraConfig,
    /// Code that lint skips, because an ignore file matches it.
    HiddenCode,
    /// The repo's tsconfig.json doesn't keep stan's settings.
    LooseTypes,
    /// A Cargo setting that keeps Clippy from reporting something.
    SilencedLint,
    RedefinedCommand,
    OtherToolVersion,
    /// mise doesn't use something that stan's file asks for.
    LeftOut,
    GithubSetting,
}

impl From<&Change> for Problem {
    fn from(change: &Change) -> Self {
        let (kind, message, fix) = match change.action {
            Action::Update if change.path == config::FILE => {
                (Kind::OldVersion, "Its version is from an older stan", "Run stan apply")
            }
            Action::New => (Kind::Missing, "Missing", "Run stan apply"),
            Action::Update => (
                Kind::Changed,
                "Doesn't match stan.toml",
                "Run stan apply; to keep an edit made here, put it in stan.toml first",
            ),
            Action::Edit => (
                Kind::Changed,
                "stan's section doesn't match stan.toml",
                "Run stan apply",
            ),
            Action::Replace => (
                Kind::Unmanaged,
                "stan didn't write this file",
                "Run stan apply to replace it",
            ),
            Action::Delete => (Kind::Unneeded, "No longer needed", "Run stan apply"),
        };
        Self {
            kind,
            path: change.path.clone(),
            message: message.to_owned(),
            fix: fix.to_owned(),
        }
    }
}
