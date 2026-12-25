//! GitHub's own settings for a repo. stan reads them through gh and reports them, but never changes them.

use std::process::Command;

use serde::Deserialize;
use serde::de::DeserializeOwned;

use crate::config::Repo;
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

/// What workflows may do, as GitHub's API names the setting.
#[derive(Deserialize)]
struct Actions {
    can_approve_pull_request_reviews: bool,
}

/// The settings that let a commit on the main branch skip the check of its title, and the one that stops releases.
pub fn problems(repo: &Repo) -> Result<Vec<Problem>, String> {
    let answer = ask(repo, "")?;
    let page: Page = parsed(&answer)?;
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
    let problem = |settings: &str, message: &str, fix: &str| Problem {
        kind: Kind::GithubSetting,
        path: format!("{}/{settings}", page.html_url),
        message: message.to_owned(),
        fix: fix.to_owned(),
    };
    let wrong = cases.into_iter().filter(|(is_wrong, ..)| *is_wrong);
    let wrong = wrong.map(|(_, message, fix)| problem("settings", message, fix));
    let mut problems: Vec<Problem> = wrong.collect();
    if repo.config.release().is_some() {
        let answer = ask(repo, "/actions/permissions/workflow").map_err(|problem| {
            let who = format!("admins of {}", page.html_url);
            format!("GitHub only shows the Actions settings to {who}: {problem}")
        })?;
        let actions: Actions = parsed(&answer)?;
        if !actions.can_approve_pull_request_reviews {
            let message = "GitHub Actions can't open the pull request for a release";
            let fix = "Turn on 'Allow GitHub Actions to create and approve pull requests'";
            problems.push(problem("settings/actions", message, fix));
        }
    }
    Ok(problems)
}

/// GitHub's answer about the repo, or about a part of it.
fn ask(repo: &Repo, part: &str) -> Result<String, String> {
    // gh fills in the owner and the name from the repo's remote.
    let path = "repos/{owner}/{repo}".to_owned() + part;
    output(Command::new("gh").args(["api", &path]).current_dir(&repo.root))
}

fn parsed<T: DeserializeOwned>(answer: &str) -> Result<T, String> {
    serde_json::from_str(answer).map_err(|error| format!("gh printed something stan can't read: {error}"))
}
