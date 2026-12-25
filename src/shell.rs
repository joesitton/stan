//! Parts of the commands that stan generates, which a shell runs.

use crate::values::Glob;

/// Text as one word for the shell.
pub fn quoted(text: &str) -> String {
    format!("'{}'", text.replace('\'', r"'\''"))
}

/// Tell git to look only at the files that match a glob, without those to skip.
pub fn pathspecs<'a>(globs: impl IntoIterator<Item = &'a str>, skipped: impl IntoIterator<Item = &'a Glob>) -> String {
    let wanted = globs.into_iter().map(|glob| format!(":(glob){glob}"));
    let skipped = skipped.into_iter();
    let skipped = skipped.map(|glob| format!(":(exclude,glob){}", glob.as_str()));
    let paths: Vec<String> = wanted.chain(skipped).map(|path| quoted(&path)).collect();
    paths.join(" ")
}

/// Let git write the names of files to a temporary file, "$list", for the command that comes next. A pipe would hide
/// that git failed; git grep exits with 1 when there are no files. The options keep a teammate's own git settings from
/// changing the list.
pub fn with_list(format: &str, files: &str, command: &str) -> String {
    let git = "git -c core.quotePath=false grep --untracked --no-recurse-submodules --no-color";
    let list = format!("{{ {git} {format} -e '' -- {files} > \"$list\" || test $? -eq 1; }}");
    format!("list=$(mktemp) && trap 'rm -f \"$list\"' EXIT && {list} && {command}")
}
