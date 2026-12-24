//! Python: Ruff lints and formats, ty checks types, and uv installs what the repo needs.

use crate::config::Python;
use crate::languages::Toolchain;
use crate::values::{Folder, Glob};

pub fn toolchain(python: &Python, exclude: &[Glob]) -> Toolchain {
    Toolchain {
        tools: &[("ruff", "0.17.8"), ("ty", "1.5.0"), ("uv", "0.14.0")],
        files: &["*.py", "*.pyi"],
        ignored: &[
            "__pycache__/",
            "*.py[cod]",
            ".venv/",
            "*.egg-info/",
            ".pytest_cache/",
            ".ruff_cache/",
            "build/",
            "dist/",
        ],
        format: vec!["ruff check --fix --exit-zero".to_owned(), "ruff format".to_owned()],
        lint: vec![
            ("ruff", "ruff check".to_owned()),
            ("ruff-format", "ruff format --check".to_owned()),
        ],
        test: vec!["uv run --locked pytest".to_owned()],
        // ty looks for the repo's dependencies in .venv, which uv sync fills.
        typecheck: vec!["uv sync --locked".to_owned(), ty_check(python, exclude)],
    }
}

/// Paths can't hold a quote, so quoting them is enough to keep the shell from changing them.
fn ty_check(python: &Python, exclude: &[Glob]) -> String {
    let mut command = format!(
        "ty check --error-on-warning --force-exclude --python-version {}",
        python.version
    );
    for glob in exclude {
        command += &format!(" --exclude '{}'", glob.as_str());
    }
    for folder in python.source.iter().map(Folder::as_str) {
        command += &format!(" '{folder}'");
    }
    command
}
