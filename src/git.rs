//! Asking git which files of a repo to look at, and where the work on it started.

use std::collections::BTreeSet;
use std::fmt::Display;
use std::path::Path;
use std::process::Command;

use crate::programs::output;
use crate::values::Glob;

/// The names that one of git's commands lists, out of those that match a glob, without those to skip. The command has to
/// end each name with a NUL character. A name can also be that of a folder, or of a file that is gone.
pub fn files<'a>(
    root: &Path,
    arguments: &[&str],
    globs: impl IntoIterator<Item = impl Display>,
    skipped: impl IntoIterator<Item = &'a Glob>,
) -> Result<BTreeSet<String>, String> {
    let mut git = Command::new("git");
    git.args(arguments).arg("--").args(pathspecs(globs, skipped));
    let listed = output(git.current_dir(root))?;
    Ok(listed.split_terminator('\0').map(str::to_owned).collect())
}

/// The repo's files that match a glob, also new ones, without those that .gitignore matches.
pub fn own_files<'a>(
    root: &Path,
    globs: impl IntoIterator<Item = impl Display>,
    skipped: impl IntoIterator<Item = &'a Glob>,
) -> Result<BTreeSet<String>, String> {
    let arguments = ["ls-files", "-z", "--cached", "--others", "--exclude-standard"];
    let mut files = files(root, &arguments, globs, skipped)?;
    // git still lists a tracked file after it is deleted.
    files.retain(|path| root.join(path).is_file());
    Ok(files)
}

/// Tell git to look only at the files that match a glob, without those to skip.
pub fn pathspecs<'a>(
    globs: impl IntoIterator<Item = impl Display>,
    skipped: impl IntoIterator<Item = &'a Glob>,
) -> Vec<String> {
    let wanted = globs.into_iter().map(|glob| format!(":(glob){glob}"));
    let skipped = skipped.into_iter();
    let skipped = skipped.map(|glob| format!(":(exclude,glob){}", glob.as_str()));
    wanted.chain(skipped).collect()
}

/// Whether the repo has a tag with a name like one of these, which can have a * in them.
pub fn has_tag(root: &Path, names: &[&str]) -> Result<bool, String> {
    let mut git = Command::new("git");
    let listed = output(git.args(["tag", "--list"]).args(names).current_dir(root))?;
    Ok(!listed.trim().is_empty())
}

/// The last commit that the current branch has in common with another branch or commit.
pub fn shared_commit(root: &Path, other: &str) -> Result<String, String> {
    let ask = |arguments: &[&str]| {
        let mut git = Command::new("git");
        git.arg("rev-parse").args(arguments);
        output(git.current_dir(root))
    };
    let other = ask(&["--verify", "--end-of-options", &format!("{other}^{{commit}}")])?;
    // git puts a ^ before each commit that both sides have. After merges in both directions there can be several, and any
    // of them will do.
    let range = ask(&[&format!("{}...HEAD", other.trim())])?;
    let shared = range.lines().find_map(|line| line.strip_prefix('^'));
    shared
        .map(str::to_owned)
        .ok_or_else(|| "it has no commit in common with this branch".to_owned())
}
