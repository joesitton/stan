//! stan's section of `.gitignore`.

use crate::config::Config;
use crate::files::Output;
use crate::languages::toolchains;

/// What editors, agents and macOS leave behind in any repo.
const EVERYWHERE: [&str; 4] = [".DS_Store", ".idea/", ".cortexkit/", ".codebase-memory/"];

pub fn output(config: &Config) -> Output {
    let toolchains = toolchains(config);
    let ignored = toolchains.iter().flat_map(|toolchain| toolchain.ignored);
    let lines = EVERYWHERE.iter().chain(ignored);
    Output::Section {
        path: ".gitignore",
        text: lines.map(|line| format!("{line}\n")).collect(),
    }
}
