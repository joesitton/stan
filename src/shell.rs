//! Parts of the commands that stan generates, which a shell runs.

use crate::git;
use crate::values::Glob;

/// Text as one word for the shell. mise would read {{, {% and {# in a command as a template of its own, so two quotes
/// come between them, which the shell takes out again.
pub fn quoted(text: &str) -> String {
    let mut word = String::from("'");
    let mut rest = text.chars().peekable();
    while let Some(letter) = rest.next() {
        match letter {
            '\'' => word += r"'\''",
            '{' if matches!(rest.peek(), Some('{' | '%' | '#')) => word += "{''",
            letter => word.push(letter),
        }
    }
    word + "'"
}

/// The arguments that tell git which files to look at.
pub fn pathspecs<'a>(globs: impl IntoIterator<Item = &'a str>, skipped: impl IntoIterator<Item = &'a Glob>) -> String {
    let paths = git::pathspecs(globs, skipped);
    let paths: Vec<String> = paths.iter().map(|path| quoted(path)).collect();
    paths.join(" ")
}

/// Fail when a tool skips one of git's files, because it may pass without saying so. `read` is a command that prints the
/// full path of every file the tool reads. git prints its paths from the repo's root.
pub fn skipped_files(files: &str, read: &str, fix: &str) -> String {
    let relative = r#"while IFS= read -r file; do printf '%s\n' "${file#"$root/"}"; done"#;
    let compare = format!("{read} | {relative} | grep -vxFf - \"$list\"");
    let fail = format!("echo {}; exit 1", quoted(fix));
    // Tools differ in which path they print when a symlink leads to the repo, so this goes to the real one.
    let command = format!("cd -P . && root=$PWD && if {compare}; then {fail}; fi");
    with_list("-l", files, &command)
}

/// Let git write the names of files to a temporary file, "$list", for the command that comes next. A pipe would hide
/// that git failed; git grep exits with 1 when there are no files. The options keep a teammate's own git settings from
/// changing the list, and keep each name as it is on the disk.
pub fn with_list(format: &str, files: &str, command: &str) -> String {
    let names = "-c core.quotePath=false -c core.precomposeUnicode=false";
    let git = format!("git {names} grep --untracked --no-recurse-submodules --no-color");
    let list = format!("{{ {git} {format} -e '' -- {files} > \"$list\" || test $? -eq 1; }}");
    format!("list=$(mktemp) && trap 'rm -f \"$list\"' EXIT && {list} && {command}")
}
