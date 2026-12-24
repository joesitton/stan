//! `stan.toml`: where it is found, and what makes it invalid.

use std::fs;

use tempfile::TempDir;

use crate::support::{Run, stan};

const VALID: &str = r#"version = "0.1.0"
preset = "base"
languages = ["python"]
exclude = ["src/gen/**"]

[python]
version = "3.14"
source = ["src", "tests"]

[commands]
lint_extra = ["bunx stylelint '**/*.css'"]
test = "pytest"

[[exception]]
rule = "python/likely-bugs"
paths = ["scripts/legacy/**"]
reason = "Runs on a host with an old Python."

[[exception]]
rule = "python/exception-chaining"
reason = "The whole repo is a prototype."
"#;

#[test]
fn a_valid_file_is_accepted() {
    let run = explain_in(&repo(VALID), "");
    assert_eq!(run.err, "");
    assert_eq!(run.code, Some(0));
}

#[test]
fn the_file_is_found_from_a_folder_below_it() {
    let run = explain_in(&repo("colour = true\n"), "src");
    let message = "stan: stan.toml:1: unknown field `colour`";
    assert!(run.err.starts_with(message), "{}", run.err);
    assert_eq!(run.code, Some(2));
}

#[test]
fn a_file_above_the_repo_is_not_used() {
    let outer = repo("colour = true\n");
    fs::create_dir(outer.path().join("src/.git")).unwrap();
    let run = explain_in(&outer, "src");
    assert_eq!(run.err, "");
    assert_eq!(run.code, Some(0));
}

#[test]
fn a_mistake_is_reported_with_its_line() {
    assert_refused("\"base\"", "\"base", "stan.toml:2: ");
    assert_refused("\"base\"", "\"best\"", "stan.toml:2: unknown variant `best`");
    assert_refused("[\"python\"]", "[\"cobol\"]", "stan.toml:3: unknown variant `cobol`");
    assert_refused("source =", "sources =", "stan.toml:8: unknown field `sources`");
}

#[test]
fn an_exception_needs_a_known_rule_and_a_reason() {
    assert_refused(
        "python/likely-bugs",
        "python/likely-bug",
        "stan.toml:15: no rule is called 'python/likely-bug'\n",
    );
    assert_refused(
        "reason = \"Runs on a host with an old Python.\"\n",
        "",
        "stan.toml:14: missing field `reason`",
    );
    assert_refused(
        "Runs on a host with an old Python.",
        " ",
        "stan.toml:17: an exception needs a reason\n",
    );
}

#[test]
fn an_exception_with_an_empty_list_of_paths_is_refused() {
    assert_refused(
        "[\"scripts/legacy/**\"]",
        "[]",
        "stan.toml:16: name at least one path, or leave out paths to cover the whole repo\n",
    );
}

fn explain_in(repo: &TempDir, folder: &str) -> Run {
    stan(&repo.path().join(folder), &["explain", "B904"])
}

/// A repo with a stan.toml and one folder.
fn repo(config: &str) -> TempDir {
    let repo = tempfile::tempdir().unwrap();
    fs::create_dir(repo.path().join(".git")).unwrap();
    fs::create_dir(repo.path().join("src")).unwrap();
    fs::write(repo.path().join("stan.toml"), config).unwrap();
    repo
}

/// Check that a changed copy of the valid file is refused, with the start of the message.
#[track_caller]
fn assert_refused(from: &str, to: &str, message: &str) {
    assert!(VALID.contains(from), "the valid file has no {from:?}");
    let run = explain_in(&repo(&VALID.replacen(from, to, 1)), "");
    assert!(run.err.starts_with(&format!("stan: {message}")), "{}", run.err);
    assert_eq!(run.out, "");
    assert_eq!(run.code, Some(2));
}
