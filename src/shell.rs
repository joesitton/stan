//! Parts of the commands that stan generates, which a shell runs.

use crate::config::Config;
use crate::rules::Rule;

/// Text as one word for the shell.
pub fn quoted(text: &str) -> String {
    format!("'{}'", text.replace('\'', r"'\''"))
}

/// Tell git to look only at the files that match a glob, without those a rule skips.
pub fn pathspecs<'a>(globs: impl IntoIterator<Item = &'a str>, config: &Config, rule: &Rule) -> String {
    let wanted = globs.into_iter().map(|glob| format!(":(glob){glob}"));
    let skipped = config.skipped_paths(rule);
    let skipped = skipped.map(|glob| format!(":(exclude,glob){}", glob.as_str()));
    let paths: Vec<String> = wanted.chain(skipped).map(|path| quoted(&path)).collect();
    paths.join(" ")
}
