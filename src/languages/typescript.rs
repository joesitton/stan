//! TypeScript: Biome lints and formats, tsc checks types, and Bun installs what the repo needs and runs the tests.

use crate::config::{Config, Language, Runner, Typescript};
use crate::languages::Toolchain;
use crate::outputs::biome;
use crate::shell::{pathspecs, skipped_files};

pub const INSTALL: &str = "bun install --frozen-lockfile";
pub const TEST: &str = "bun test";

/// Without the strict-types rule, the repo's own tsconfig.json decides how strict this is. bun run would prefer a script
/// called tsc in package.json.
const TSC: &str = "bun x --no-install tsc --noEmit";

pub fn toolchain(typescript: &Typescript, config: &Config) -> Toolchain {
    let Runner::Bun = typescript.runner;
    Toolchain {
        conga: "javascript",
        conga_skips: &["**/*.js", "**/*.jsx", "**/*.mjs", "**/*.cjs"],
        tools: vec![("biome", "2.6.12"), ("bun", "1.5.0")],
        ignored: &["node_modules/", "*.tsbuildinfo", "dist/"],
        other_configs: vec![biome::OTHER_CONFIGS],
        // The first run fails when lint finds something it can't fix. The second one fails only when it can't format.
        format: vec!["biome check --write || biome check --write --linter-enabled=false".to_owned()],
        lint: vec![(
            "biome",
            "biome check --error-on-warnings --max-diagnostics=none".to_owned(),
        )],
        test: vec![INSTALL.to_owned(), TEST.to_owned()],
        typecheck: vec![INSTALL.to_owned(), TSC.to_owned(), all_files(config)],
    }
}

/// tsc skips a file when tsconfig.json, or a config that this extends, doesn't include it.
fn all_files(config: &Config) -> String {
    let globs = Language::Typescript.files().iter().map(|name| format!("**/{name}"));
    let globs: Vec<String> = globs.collect();
    let files = pathspecs(globs.iter().map(String::as_str), &config.exclude);
    let fix = "tsc skips these files. Name them in files in tsconfig.json, or cover them with include. Generated code goes in exclude in stan.toml.";
    skipped_files(&files, &format!("{TSC} --listFilesOnly"), fix)
}
