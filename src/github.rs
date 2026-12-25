//! GitHub's own settings for a repo. stan reads them through gh and reports them, but never changes them.

use std::path::Path;
use std::process::Command;

use serde::Deserialize;

use crate::problems::{Kind, Problem};
use crate::programs::output;

/// How GitHub merges pull requests, as its API names the settings.
#[derive(Deserialize)]
struct Merging {
    allow_squash_merge: bool,
    allow_merge_commit: bool,
    allow_rebase_merge: bool,
    squash_merge_commit_title: String,
}

#[derive(Deserialize)]
struct Page {
    html_url: String,
}

/// The settings that let a commit on the main branch skip the check of its title.
pub fn problems(root: &Path) -> Result<Vec<Problem>, String> {
    // gh fills in the owner and the name from the repo's remote.
    let mut gh = Command::new("gh");
    gh.args(["api", "repos/{owner}/{repo}"]).current_dir(root);
    let answer = output(&mut gh)?;
    let unreadable = |error| format!("gh printed something stan can't read: {error}");
    let page: Page = serde_json::from_str(&answer).map_err(unreadable)?;
    // GitHub leaves these out for someone who can't write to the repo.
    let merging: Merging = serde_json::from_str(&answer).map_err(|_| {
        let who = "people who can write to";
        format!("GitHub only shows the merge settings to {who} {}", page.html_url)
    })?;

    let cases = [
        (
            !merging.allow_squash_merge,
            "Pull requests can't be squashed",
            "Turn on 'Allow squash merging'",
        ),
        (
            merging.allow_merge_commit,
            "Merge commits skip the check of the title",
            "Turn off 'Allow merge commits'",
        ),
        (
            merging.allow_rebase_merge,
            "Rebase merges skip the check of the title",
            "Turn off 'Allow rebase merging'",
        ),
        (
            merging.squash_merge_commit_title != "PR_TITLE",
            "A squashed commit doesn't always get the title of its pull request",
            "Set the default commit message for squash merging to one that starts with the pull request title",
        ),
    ];
    let wrong = cases.into_iter().filter(|(is_wrong, ..)| *is_wrong);
    let problems = wrong.map(|(_, message, fix)| Problem {
        kind: Kind::GithubSetting,
        path: format!("{}/settings", page.html_url),
        message: message.to_owned(),
        fix: fix.to_owned(),
    });
    Ok(problems.collect())
}
