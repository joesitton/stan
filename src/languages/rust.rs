//! Rust: rustfmt formats, Clippy lints, and Cargo builds and tests. They all come with the Rust on the machine, because
//! mise would ignore the version in a repo's rust-toolchain.toml.

use crate::config::Config;
use crate::languages::Toolchain;
use crate::outputs::{clippy, rustfmt};
use crate::rules::Rule;
use crate::shell::{pathspecs, skipped_files};

/// These two are called by their own names, because an alias in the repo's Cargo config can replace cargo fmt and cargo
/// clippy.
const RUSTFMT: &str = "cargo-fmt fmt --all";
/// A wrapper from the repo's Cargo config could give the compiler options that silence Clippy. Lint does without one.
const CLIPPY: &str = "CLIPPY_CONF_DIR=. RUSTC_WRAPPER= cargo-clippy clippy --locked --workspace --all-targets";

pub fn toolchain(config: &Config, rules: &[&Rule]) -> Toolchain {
    let mut toolchain = Toolchain {
        conga: "rust",
        conga_skips: &[],
        tools: Vec::new(),
        ignored: &["/target/"],
        other_configs: Vec::new(),
        format: Vec::new(),
        lint: Vec::new(),
        test: vec!["cargo test --locked --workspace".to_owned()],
        typecheck: vec![
            "cargo check --locked --workspace --all-targets".to_owned(),
            all_files(config),
        ],
    };
    if rustfmt::is_used(rules) {
        // Otherwise a config nearer to a file would win.
        let managed = format!("--config-path {}", rustfmt::PATH);
        toolchain.format.push(format!("{RUSTFMT} -- {managed}"));
        let check = format!("{RUSTFMT} --check -- {managed}");
        toolchain.lint.push(("rustfmt", check));
    }
    if let Some(lints) = clippy::lints(config, rules) {
        toolchain.other_configs.push(clippy::OTHER_CONFIGS);
        // Clippy only sees the code of the features that are on. When the first run fails, the second one would mostly
        // repeat it.
        let check = format!("{CLIPPY} -- {lints} && {CLIPPY} --all-features -- {lints}");
        toolchain.lint.push(("clippy", check));
    }
    toolchain
}

/// Cargo skips a file that no mod line leads to. rustfmt follows those lines too, also to code for another system, but
/// not one with #[rustfmt::skip].
fn all_files(config: &Config) -> String {
    // rustfmt lists nothing when the repo's own settings turn it off.
    let list = format!("{RUSTFMT} -- --check --verbose --config disable_all_formatting=false");
    // A #[path] can lead through a folder and back out of it, and git's names never do.
    let read = format!("{list} | sed -n 's/^Formatting //p' | tr '\\n' '\\0' | xargs -0 -r realpath");
    let fix = "No mod line leads to these files, or only one with #[rustfmt::skip]. Without a mod line, Cargo skips a file: add one, or delete the file. With #[rustfmt::skip], move that to the items in the file. Generated code, a file that only a macro reads and code that nobody builds go in exclude in stan.toml.";
    skipped_files(&pathspecs(["**/*.rs"], &config.exclude), &read, fix)
}
