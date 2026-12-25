//! stan's section of `.gitignore`.

use std::collections::HashSet;

use crate::config::{Config, Feature};
use crate::files::{Comment, Output};
use crate::languages::toolchains;
use crate::outputs::{lefthook, releases};
use crate::rules::Rule;

/// What editors, agents and macOS leave behind in any repo.
const EVERYWHERE: [&str; 4] = [".DS_Store", ".idea/", ".cortexkit/", ".codebase-memory/"];

pub fn output(config: &Config, rules: &[&Rule]) -> Output {
    let toolchains = toolchains(config, rules);
    let ignored = toolchains.iter().flat_map(|toolchain| toolchain.ignored);
    let hooks = config.has(Feature::Hooks).then_some(&lefthook::PERSONAL);
    let archives = config.has(Feature::Releases).then_some(&releases::FOLDER);
    // Two languages can have the same build folder.
    let mut seen = HashSet::new();
    let lines = EVERYWHERE.iter().chain(hooks).chain(archives).chain(ignored);
    let lines = lines.filter(|line| seen.insert(**line));
    Output::Section {
        path: ".gitignore",
        comment: Comment::Hash,
        text: Some(lines.map(|line| format!("{line}\n")).collect()),
    }
}
