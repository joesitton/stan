//! `stan explain`: finding a rule and printing it.

use std::collections::BTreeSet;
use std::io;

use serde_json::{Value, json};
use stan::config::Language;

use crate::examples::config;
use crate::support::{Repo, Run, command, finish, stan};

#[test]
fn a_tool_code_finds_the_rule_that_names_it() {
    let footer = "python/exception-chaining, ruff";
    assert_explains(&explain(&["B904"]), footer);
}

#[test]
fn a_tool_code_finds_the_rule_that_covers_its_family() {
    let footer = "python/likely-bugs, ruff";
    assert_explains(&explain(&["B006"]), footer);
}

/// Biome prints its rules with their group. One that no rule names comes from the set that Biome recommends.
#[test]
fn a_biome_rule_finds_the_rule_that_turns_it_on() {
    let named = "typescript/no-explicit-any, biome";
    assert_explains(&explain(&["lint/suspicious/noExplicitAny"]), named);
    let recommended = "typescript/likely-bugs, biome";
    assert_explains(&explain(&["lint/suspicious/noDebugger"]), recommended);
}

#[test]
fn a_tool_that_checks_several_languages_is_named_once() {
    let footer = "shared/suppression-reason, ast-grep, git-grep, golangci-lint";
    assert_explains(&explain(&["suppression-reason"]), footer);
}

#[test]
fn a_go_linter_finds_the_rule_that_turns_it_on() {
    let linter = "go/security, golangci-lint";
    assert_explains(&explain(&["gosec"]), linter);
    let formatter = "go/format, golangci-format";
    assert_explains(&explain(&["gofumpt"]), formatter);
}

/// Clippy and rustc print the names of their lints with dashes, but the code has them with underscores.
#[test]
fn a_rust_lint_finds_the_rule_that_turns_it_on() {
    let unsafety = "rust/no-unsafe, clippy";
    for name in ["unsafe_code", "unsafe-code"] {
        assert_explains(&explain(&[name]), unsafety);
    }
    // Any other lint of Clippy's fails because it is a warning.
    let lint = "rust/lint, clippy, git-grep";
    assert_explains(&explain(&["clippy::len_zero"]), lint);
    let complexity = "shared/cognitive-complexity, complexipy, biome, golangci-lint, clippy";
    assert_explains(&explain(&["clippy::cognitive-complexity"]), complexity);
}

#[test]
fn a_workflow_audit_finds_the_rule_that_turns_it_on() {
    let footer = "github/pinned-actions, zizmor";
    assert_explains(&explain(&["unpinned-uses"]), footer);
}

#[test]
fn a_name_in_two_languages_needs_its_folder() {
    let run = explain(&["no-global-state"]);
    let ids = "go/no-global-state, python/no-global-state";
    assert_eq!(
        run.err,
        format!("stan: several rules are called 'no-global-state': {ids}\n")
    );
    assert_eq!(run.out, "");
    assert_eq!(run.code, Some(2));
    let footer = "go/no-global-state, golangci-lint";
    assert_explains(&explain(&["go/no-global-state"]), footer);
}

#[test]
fn a_name_without_its_folder_is_enough() {
    let footer = "python/structured-concurrency, ast-grep";
    assert_explains(&explain(&["structured-concurrency"]), footer);
}

#[test]
fn an_unknown_rule_is_an_error() {
    // FAST001 starts with F, but it is not one of Ruff's F codes. stan leaves the Biome rule off, and zizmor only checks
    // the last one when it is told to be stricter.
    for name in ["nope", "FAST001", "lint/style/noNonNullAssertion", "self-hosted-runner"] {
        let run = explain(&[name]);
        assert_eq!(run.err, format!("stan: no rule or tool code is called '{name}'\n"));
        assert_eq!(run.out, "");
        assert_eq!(run.code, Some(2));
    }
}

#[test]
fn a_rule_is_also_available_as_json() {
    let run = explain(&["B904", "--json"]);
    assert_eq!(run.err, "");
    let rule: Value = serde_json::from_str(&run.out).expect("the output is JSON");
    assert_eq!(rule["id"], "python/exception-chaining");
    assert_eq!(rule["title"], "Chain an exception to its cause");
    assert_eq!(rule["tier"], "core");
    assert_eq!(rule["applies"], json!(["**/*.py"]));
    assert_eq!(rule["tools"], json!(["ruff"]));
    assert_eq!(rule["bad"][0]["language"], "python");
    let code = rule["good"][0]["code"].as_str().expect("an example has code");
    assert!(code.contains("from error\n"), "{code}");
    assert_eq!(run.code, Some(0));
}

#[test]
fn a_rule_is_printed_with_its_reason_and_examples() {
    let run = explain(&["python/structured-concurrency"]);
    assert_eq!(run.err, "");
    assert_eq!(
        run.out,
        r#"core rule  Run concurrent work in a TaskGroup

  When one task fails, a TaskGroup cancels the others and reports every error.
  With gather, the other tasks keep running after the first failure.

bad

  """Load records."""

  import asyncio


  async def load_all(first, second) -> tuple[str, str]:
      """Load both records."""
      return await asyncio.gather(first(), second())

good

  """Load records."""

  import asyncio


  async def load_all(first, second) -> tuple[str, str]:
      """Load both records."""
      async with asyncio.TaskGroup() as group:
          a = group.create_task(first())
          b = group.create_task(second())
      return a.result(), b.result()

python/structured-concurrency, ast-grep
"#
    );
    assert_eq!(run.code, Some(0));
}

/// It is what the code will be judged by.
#[test]
fn a_reviewers_question_comes_after_the_reason() {
    let question = "Do the tests run the code, rather than search its source text?";
    let run = explain(&["test-behavior"]);
    let text = format!("a user has to see.\n\n  A reviewer asks: {question}\n\nbad\n");
    assert!(run.out.contains(&text), "{}", run.out);
    for (rule, questions) in [("test-behavior", json!([question])), ("B904", json!([]))] {
        let run = explain(&[rule, "--json"]);
        let shown: Value = serde_json::from_str(&run.out).expect("the output is JSON");
        assert_eq!(shown["questions"], questions, "{rule}");
    }
}

/// A shared rule can have a different check and different examples in each language.
#[test]
fn a_repo_only_sees_what_is_about_its_languages() {
    let shown = |languages: &[Language], rule: &str| -> Value {
        let repo = Repo::new(&[("stan.toml", &config(languages))]);
        let run = repo.stan(&["explain", rule, "--json"]);
        assert_eq!(run.err, "");
        serde_json::from_str(&run.out).expect("the output is JSON")
    };
    let languages = |rule: &Value| {
        let examples = [&rule["bad"], &rule["good"]].map(|list| list.as_array().expect("there are examples"));
        let names = examples
            .into_iter()
            .flatten()
            .map(|example| example["language"].to_string());
        names.collect::<BTreeSet<_>>()
    };
    let only = |language: &str| BTreeSet::from([format!("\"{language}\"")]);

    let python = shown(&[Language::Python], "guard-clauses");
    assert_eq!(languages(&python), only("python"));
    assert_eq!(python["tools"], json!(["reviewer"]));
    let go = shown(&[Language::Go], "guard-clauses");
    assert_eq!(languages(&go), only("go"));
    assert_eq!(go["tools"], json!(["golangci-lint"]));
    // A tool checks this one in Python, so there is nothing to ask.
    let wrappers = shown(&[Language::Python], "no-pass-through-wrappers");
    assert_eq!(wrappers["questions"], json!([]));

    // A rule for another language is still shown whole.
    let foreign = shown(&[Language::Python], "go/no-global-state");
    assert_eq!(languages(&foreign), only("go"));
    assert_eq!(foreign["tools"], json!(["golangci-lint"]));
}

#[test]
fn badges_have_color_unless_no_color_is_set() {
    let directory = tempfile::tempdir().unwrap();
    let forced = || {
        let mut command = command(directory.path());
        command.args(["explain", "B904"]).env("CLICOLOR_FORCE", "1");
        command
    };
    // Bold black text on bright blue, red and green.
    let colored = finish(&mut forced()).out;
    for badge in ["104m core rule ", "101m bad ", "102m good "] {
        let badge = format!("\u{1b}[1m\u{1b}[30m\u{1b}[{badge}\u{1b}[0m");
        assert!(colored.contains(&badge), "no {badge:?} in {colored:?}");
    }
    let plain = finish(forced().env("NO_COLOR", "1")).out;
    assert_eq!(plain, explain(&["B904"]).out);
}

#[test]
fn a_reader_that_stops_early_is_not_an_error() {
    let directory = tempfile::tempdir().unwrap();
    for options in [&["explain", "B904"][..], &["explain", "B904", "--json"]] {
        let (reader, writer) = io::pipe().unwrap();
        drop(reader);
        let run = finish(command(directory.path()).args(options).stdout(writer));
        assert_eq!(run.err, "");
        assert_eq!(run.code, Some(0));
    }
}

#[track_caller]
fn assert_explains(run: &Run, footer: &str) {
    assert_eq!(run.err, "");
    assert_eq!(run.out.lines().last(), Some(footer));
    assert_eq!(run.code, Some(0));
}

/// Explain a rule outside any repo.
fn explain(arguments: &[&str]) -> Run {
    let directory = tempfile::tempdir().unwrap();
    stan(directory.path(), &[&["explain"], arguments].concat())
}
