//! TypeScript: Biome lints and formats, tsc checks types, and Bun installs what the repo needs and runs the tests.

use crate::config::{Config, Language, Runner, Typescript};
use crate::languages::Toolchain;
use crate::outputs::biome;
use crate::shell::{pathspecs, quoted, with_list};

/// Without the strict-types rule, the repo's own tsconfig.json decides how strict this is. bun run would prefer a script
/// called tsc in package.json.
const TSC: &str = "bun x --no-install tsc --noEmit";

pub fn toolchain(typescript: &Typescript, config: &Config) -> Toolchain {
    let Runner::Bun = typescript.runner;
    let install = "bun install --frozen-lockfile".to_owned();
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
        test: vec![install.clone(), "bun test".to_owned()],
        typecheck: vec![install, TSC.to_owned(), skipped_files(config)],
    }
}

/// Fail when tsc doesn't read one of the repo's files. It passes then, whether the reason is in tsconfig.json or in a
/// config that this extends. tsc prints full paths, and git prints them from the repo's root.
fn skipped_files(config: &Config) -> String {
    let globs = Language::Typescript.files().iter().map(|name| format!("**/{name}"));
    let globs: Vec<String> = globs.collect();
    let files = pathspecs(globs.iter().map(String::as_str), &config.exclude);
    let read = r#"while IFS= read -r file; do printf '%s\n' "${file#"$root/"}"; done"#;
    let fix = "tsc skips these files. Add them to include in tsconfig.json, or to exclude in stan.toml if they are generated.";
    let compare = format!(
        "root=$(pwd -P) && if {TSC} --listFilesOnly | {read} | grep -vxFf - \"$list\"; then echo {}; exit 1; fi",
        quoted(fix)
    );
    with_list("-l", &files, &compare)
}
