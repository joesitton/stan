//! stan's section of `.gitignore`.

use std::collections::HashSet;

use crate::config::Config;
use crate::files::Output;
use crate::languages::toolchains;
use crate::rules::Rule;

/// What editors, agents and macOS leave behind in any repo.
const EVERYWHERE: [&str; 4] = [".DS_Store", ".idea/", ".cortexkit/", ".codebase-memory/"];

pub fn output(config: &Config, rules: &[&Rule]) -> Output {
    let toolchains = toolchains(config, rules);
    let ignored = toolchains.iter().flat_map(|toolchain| toolchain.ignored);
    // Two languages can have the same build folder.
    let mut seen = HashSet::new();
    let lines = EVERYWHERE.iter().chain(ignored).filter(|line| seen.insert(**line));
    Output::Section {
        path: ".gitignore",
        text: lines.map(|line| format!("{line}\n")).collect(),
    }
}
