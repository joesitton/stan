//! Python: Ruff lints and formats, complexipy limits complexity, ty checks types, and uv installs what the repo needs.

use crate::config::{Config, Python};
use crate::languages::Toolchain;
use crate::outputs::ruff;
use crate::rules::{Enforcement, Rule, enforced};
use crate::shell::{pathspecs, quoted};
use crate::values::{Folder, Glob};

pub fn toolchain(python: &Python, config: &Config, rules: &[&Rule]) -> Toolchain {
    let mut toolchain = Toolchain {
        conga: "python",
        tools: vec![("ruff", "0.17.8"), ("uv", "0.14.0")],
        files: &["*.py", "*.pyi"],
        ignored: &[
            "__pycache__/",
            "*.py[cod]",
            ".venv/",
            "*.egg-info/",
            ".pytest_cache/",
            ".ruff_cache/",
            ".complexipy_cache/",
            "build/",
            "dist/",
        ],
        format: vec!["ruff check --fix --exit-zero".to_owned()],
        lint: vec![("ruff", "ruff check".to_owned())],
        test: vec!["uv run --locked pytest".to_owned()],
        typecheck: Vec::new(),
    };
    if ruff::format_rule(rules).is_some() {
        toolchain.format.push("ruff format".to_owned());
        toolchain.lint.push(("ruff-format", "ruff format --check".to_owned()));
    }
    let limit = |part: &Enforcement| match part {
        Enforcement::Complexipy { max } => Some(*max),
        _ => None,
    };
    if let Some((rule, max)) = enforced(rules, limit) {
        toolchain.tools.push(("pipx:complexipy", "9.0.0"));
        toolchain.lint.push(("complexipy", complexipy(config, rule, max)));
    }
    if let Some((rule, ())) = enforced(rules, |part| matches!(part, Enforcement::Ty).then_some(())) {
        toolchain.tools.push(("ty", "1.5.0"));
        // ty looks for the repo's dependencies in .venv, which uv sync fills.
        toolchain.typecheck = vec!["uv sync --locked".to_owned(), ty_check(python, config, rule)];
    }
    toolchain
}

/// git lists the files, because complexipy skips hidden folders when it looks for them itself. A pipe would hide that git
/// failed, so the list goes through a temporary file; git grep exits with 1 when there are no files. The first three
/// options keep the repo's own config, snapshots and ignore comments from hiding a function.
fn complexipy(config: &Config, rule: &Rule, max: u16) -> String {
    let files = pathspecs(["**/*.py"], config, rule);
    let list = format!("{{ git grep --untracked -lz -e '' -- {files} > \"$list\" || test $? -eq 1; }}");
    let options = "--isolated --snapshot-ignore --no-ignore --failed --plain";
    let check = format!("xargs -0 -r complexipy {options} --max-complexity-allowed {max} < \"$list\"");
    format!("list=$(mktemp) && trap 'rm -f \"$list\"' EXIT && {list} && {check}")
}

fn ty_check(python: &Python, config: &Config, rule: &Rule) -> String {
    let version = python.version;
    let excludes = config.skipped_paths(rule).map(Glob::as_str);
    let excludes: String = excludes.map(|glob| format!(" --exclude {}", quoted(glob))).collect();
    let folders = python.source.iter().map(Folder::as_str);
    let folders: String = folders.map(|folder| format!(" {}", quoted(folder))).collect();
    format!("ty check --error-on-warning --force-exclude --python-version {version}{excludes}{folders}")
}
