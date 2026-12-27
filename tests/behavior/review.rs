//! `stan review`: which rules a reviewer has to judge, and for which files.

use std::collections::BTreeSet;
use std::process::Command;

use serde_json::Value;

use crate::examples::apply;
use crate::support::{Repo, Run, finish};

const CONFIG: &str = concat!(
    "version = \"",
    env!("CARGO_PKG_VERSION"),
    r#""
preset = "base"
languages = ["python"]
addons = ["docs"]
exclude = ["src/gen/**"]

[python]
version = "3.14"
source = ["src"]

[[exception]]
rule = "shared/guard-clauses"
paths = ["src/legacy/**"]
reason = "Old code that nobody changes."
"#
);

#[test]
fn each_rule_is_listed_with_the_changed_files_it_is_about() {
    let repo = started();
    repo.write("src/old.py", "\"\"\"Changed on main only.\"\"\"\n");
    commit(&repo);
    git(&repo, &["checkout", "--quiet", "-b", "work", "HEAD~1"]);

    apply(&repo);
    repo.write("src/notes.py", "\"\"\"Committed.\"\"\"\n");
    repo.write("src/gen/a.py", "\"\"\"Generated.\"\"\"\n");
    repo.write("src/legacy/a.py", "\"\"\"Excepted for one rule.\"\"\"\n");
    repo.remove("src/gone.py");
    commit(&repo);
    repo.write("tests/test_notes.py", "\"\"\"Staged.\"\"\"\n");
    repo.track();
    let readme = "docs/größe b/README.md";
    repo.write(readme, "Untracked.\n");

    let result = review(&repo);
    let own = ["src/notes.py", "tests/test_notes.py"];
    assert_eq!(files(&result, "shared/guard-clauses"), own);
    assert_eq!(files(&result, "shared/test-behavior"), own[1..]);
    assert_eq!(files(&result, "docs/short-readme"), [readme]);
    // Not the files that stan generates, but .gitignore is the repo's own.
    let all = [".gitignore", readme, own[0], "src/legacy/a.py", own[1]];
    let mut all = all.to_vec();
    all.sort_unstable();
    assert_eq!(files(&result, "shared/folder-holds-one-kind"), all);
    // A deleted file counts too, but only for the rules about files like it.
    assert_eq!(deleted(&result, "shared/guard-clauses"), ["src/gone.py"]);
    assert_eq!(deleted(&result, "docs/docs-in-same-change"), ["src/gone.py"]);
    assert!(deleted(&result, "shared/test-behavior").is_empty());
    // A tool checks this in Python, and the repo has no TypeScript.
    for rule in ["shared/no-pass-through-wrappers", "typescript/validate-external-input"] {
        assert!(files(&result, rule).is_empty(), "{rule}");
    }
}

#[test]
fn the_rules_are_printed_with_their_question() {
    let repo = started();
    repo.write("README.md", "# Notes\n");
    let run = repo.stan(&["review", "--base", "main"]);
    assert_eq!(run.err, "");
    assert_eq!(run.code, Some(0));
    let (first, rest) = run.out.split_once('\n').expect("there are several lines");
    assert!(first.ends_with(" rules to review  1 changed file"), "{first}");
    let question =
        "Does the README only hold what a reader needs to use this, without background or lists of what is missing?";
    let rule = format!("\n  docs/short-readme\n  {question}\n");
    assert!(rest.contains(&rule), "{rest}");
    let last = "Report each violation as: rule id, file:line, what is wrong, the fix\n";
    assert!(rest.ends_with(last), "{rest}");
}

/// Most rules are about the same files, and a list under each of them would bury the questions.
#[test]
fn rules_about_the_same_files_share_one_list() {
    let repo = started();
    repo.write("README.md", "# Notes\n");
    repo.write("src/notes.py", "\"\"\"New.\"\"\"\n");
    repo.remove("src/gone.py");
    let run = repo.stan(&["review", "--base", "main"]);
    assert_eq!(run.err, "");
    let text = run.out;
    let readme = "\n1 rule about 1 file:\n\n  README.md\n\n  docs/short-readme\n";
    assert!(text.contains(readme), "{text}");
    let lists = [
        " about 2 files:\n\n  src/notes.py\n  src/gone.py (deleted)\n\n",
        " about 3 files:\n\n  README.md\n  src/notes.py\n  src/gone.py (deleted)\n\n",
    ];
    for list in lists {
        assert_eq!(text.matches(list).count(), 1, "{list}{text}");
    }
    assert_eq!(text.matches(":\n\n  ").count(), 3, "{text}");

    // Every rule is still there, once.
    let result = review(&repo);
    let rules = result["rules"].as_array().expect("there is a list of rules");
    for rule in rules {
        let id = rule["id"].as_str().expect("an id is text");
        assert_eq!(text.matches(&format!("\n  {id}\n")).count(), 1, "{id}: {text}");
    }
}

/// Its docs can still describe what is gone.
#[test]
fn a_change_that_only_deletes_a_file_is_reviewed() {
    let repo = started();
    repo.remove("src/gone.py");
    let run = repo.stan(&["review", "--base", "main"]);
    let (first, rest) = run.out.split_once('\n').expect("there are several lines");
    assert!(first.ends_with(" rules to review  1 changed file"), "{first}");
    assert!(rest.contains("\n  docs/docs-in-same-change\n"), "{rest}");
    assert!(rest.contains("\n  src/gone.py (deleted)\n"), "{rest}");
}

#[test]
fn a_file_that_stan_deletes_is_left_out() {
    let repo = started();
    apply(&repo);
    // A rule and a page of the style guide from an older stan.
    let old = [".stan/ast-grep/python/old.yml", "docs/style/docs.md"];
    for path in old {
        repo.write(path, "# Managed by stan. Change stan.toml instead.\n");
    }
    commit(&repo);
    repo.write("stan.toml", &CONFIG.replace("addons = [\"docs\"]\n", ""));
    apply(&repo);
    for path in old {
        assert!(!repo.has(path), "{path}");
    }
    let result = review(&repo);
    assert_eq!(files(&result, "shared/folder-holds-one-kind"), ["stan.toml"]);
    assert!(deleted(&result, "shared/folder-holds-one-kind").is_empty());
}

/// The change is about files that the rules of both add-ons look at.
#[test]
fn the_rules_of_an_addon_need_that_addon() {
    let folders = |addons: &str| {
        let repo = started();
        repo.write("stan.toml", &CONFIG.replace("addons = [\"docs\"]\n", addons));
        repo.write("src/notes.py", "\"\"\"New.\"\"\"\n");
        repo.write("README.md", "# Notes\n");
        let result = review(&repo);
        let rules = result["rules"].as_array().expect("there is a list of rules").iter();
        let ids = rules.map(|rule| rule["id"].as_str().expect("an id is text"));
        let folders = ids.filter_map(|id| id.split('/').next().map(str::to_owned));
        folders.collect::<BTreeSet<_>>()
    };
    let with = |more: &[&str]| {
        let all = [&["shared"], more].concat().into_iter();
        all.map(str::to_owned).collect::<BTreeSet<_>>()
    };
    assert_eq!(folders(""), with(&[]));
    assert_eq!(folders("addons = [\"docs\"]\n"), with(&["docs"]));
    assert_eq!(folders("addons = [\"cli\", \"docs\"]\n"), with(&["cli", "docs"]));
}

/// Bun runs all of these.
#[test]
fn every_name_for_a_test_file_is_known() {
    let repo = started();
    let mut names = Vec::new();
    for kind in [".test", ".spec", "_test", "_spec"] {
        names.extend(["cts", "mts", "ts", "tsx"].map(|extension| format!("src/names{kind}.{extension}")));
    }
    names.sort_unstable();
    for name in &names {
        repo.write(name, "// Test names.\n");
    }
    repo.write("src/contest.ts", "// Not a test.\n");
    let result = review(&repo);
    for rule in ["shared/test-behavior", "shared/no-silent-test-skips"] {
        assert_eq!(files(&result, rule), names, "{rule}");
    }
}

#[test]
fn nothing_changed_means_nothing_to_review() {
    let run = started().stan(&["review", "--base", "main"]);
    assert_eq!(run.out, "ok  No changed file needs a review.\n");
    assert_eq!(run.code, Some(0));
}

/// After a merge in both directions, git finds two commits that the work could have started from.
#[test]
fn branches_that_merged_each_other_are_compared() {
    let repo = started();
    git(&repo, &["checkout", "--quiet", "-b", "work"]);
    repo.write("src/work.py", "\"\"\"From work.\"\"\"\n");
    commit(&repo);
    git(&repo, &["checkout", "--quiet", "main"]);
    repo.write("src/main.py", "\"\"\"From main.\"\"\"\n");
    commit(&repo);
    let main = git(&repo, &["rev-parse", "main"]).out;
    git(&repo, &["merge", "--quiet", "--no-edit", "work"]);
    git(&repo, &["checkout", "--quiet", "work"]);
    git(&repo, &["merge", "--quiet", "--no-edit", main.trim()]);
    let starts = git(&repo, &["merge-base", "--all", "main", "work"]).out;
    assert_eq!(starts.lines().count(), 2);

    repo.write("src/new.py", "\"\"\"New.\"\"\"\n");
    let result = review(&repo);
    let listed = files(&result, "shared/guard-clauses");
    assert!(listed.contains(&"src/new.py"), "{listed:?}");
}

#[test]
fn a_base_without_a_shared_commit_is_an_error() {
    let repo = started();
    git(&repo, &["checkout", "--quiet", "--orphan", "other"]);
    // With the same files in the same second, git would make the same commit again.
    repo.write("src/other.py", "\"\"\"Only here.\"\"\"\n");
    commit(&repo);
    let run = repo.stan(&["review", "--base", "main"]);
    assert_eq!(
        run.err,
        "stan: --base main: it has no commit in common with this branch\n"
    );
    assert_eq!(run.out, "");
    assert_eq!(run.code, Some(2));
}

#[test]
fn an_unknown_base_is_an_error() {
    // The second one must not reach git as an option.
    for base in ["mian", "--cached"] {
        let run = started().stan(&["review", &format!("--base={base}")]);
        let message = format!("stan: --base {base}: git failed: ");
        assert!(run.err.starts_with(&message), "{}", run.err);
        assert_eq!(run.out, "");
        assert_eq!(run.code, Some(2));
    }
}

/// A repo with one commit on main.
fn started() -> Repo {
    let repo = Repo::new(&[
        ("stan.toml", CONFIG),
        ("src/old.py", "\"\"\"Old.\"\"\"\n"),
        ("src/gone.py", "\"\"\"Gone soon.\"\"\"\n"),
    ]);
    git(&repo, &["checkout", "--quiet", "-B", "main"]);
    commit(&repo);
    repo
}

fn git(repo: &Repo, arguments: &[&str]) -> Run {
    let person = ["-c", "user.name=Test", "-c", "user.email=test@example.com"];
    let mut git = Command::new("git");
    git.args(person).args(arguments).current_dir(repo.root());
    let run = finish(&mut git);
    assert_eq!(run.code, Some(0), "{}{}", run.out, run.err);
    run
}

fn commit(repo: &Repo) {
    repo.track();
    git(repo, &["commit", "--quiet", "--message", "test"]);
}

/// What changed since main, as JSON.
#[track_caller]
fn review(repo: &Repo) -> Value {
    let run = repo.stan(&["review", "--base", "main", "--json"]);
    assert_eq!(run.err, "");
    assert_eq!(run.code, Some(0));
    serde_json::from_str(&run.out).expect("the output is JSON")
}

/// The files listed for a rule. Empty when the rule isn't listed.
fn files<'r>(result: &'r Value, rule: &str) -> Vec<&'r str> {
    paths(result, rule, "files")
}

fn paths<'r>(result: &'r Value, rule: &str, key: &str) -> Vec<&'r str> {
    let mut rules = result["rules"].as_array().expect("there is a list of rules").iter();
    let Some(listed) = rules.find(|listed| listed["id"] == rule) else {
        return Vec::new();
    };
    let paths = listed[key].as_array().expect("there is a list of paths").iter();
    paths.map(|path| path.as_str().expect("a path is text")).collect()
}

fn deleted<'r>(result: &'r Value, rule: &str) -> Vec<&'r str> {
    paths(result, rule, "deleted")
}
