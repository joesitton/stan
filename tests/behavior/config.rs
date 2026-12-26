//! `stan.toml`: where it is found, and what makes it invalid.

use std::fs;

use tempfile::TempDir;

use crate::support::{Run, VERSION, stan};

const VALID: &str = concat!(
    "version = \"",
    env!("CARGO_PKG_VERSION"),
    r#""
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
"#
);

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

#[test]
fn a_language_needs_its_table() {
    let message = "stan.toml:3: typescript needs a [typescript] table\n";
    assert_refused("[\"python\"]", "[\"python\", \"typescript\"]", message);
}

#[test]
fn an_exception_for_some_paths_is_refused_when_the_tool_has_one_setting_for_all() {
    assert_refused(
        "python/likely-bugs",
        "typescript/strict-types",
        "stan.toml:16: tsc has the same settings for every file; leave out paths to turn this rule off\n",
    );
    assert_refused(
        "python/likely-bugs",
        "github/pinned-actions",
        "stan.toml:16: zizmor has the same settings for every file; leave out paths to turn this rule off\n",
    );
}

/// Clippy can't treat some files differently, but complexipy can.
#[test]
fn an_exception_for_some_paths_needs_a_language_that_can_follow_it() {
    let config = VALID.replace("python/likely-bugs", "shared/cognitive-complexity");
    for (languages, path, is_refused) in [
        ("\"python\"", "scripts/legacy/**", false),
        ("\"python\", \"rust\"", "scripts/legacy/**", false),
        ("\"python\", \"rust\"", "src/legacy.py", false),
        ("\"python\", \"rust\"", "src/legacy.rs", true),
        ("\"python\", \"rust\"", "src/legacy.py\", \"src/legacy.rs", true),
        ("\"rust\"", "scripts/legacy/**", true),
    ] {
        let config = config.replacen("\"python\"", languages, 1);
        let run = explain_in(&repo(&config.replace("scripts/legacy/**", path)), "");
        let message =
            "stan: stan.toml:16: clippy has the same settings for every file; leave out paths to turn this rule off\n";
        assert_eq!(run.err, if is_refused { message } else { "" }, "{languages} {path}");
    }
}

/// Any other repo could use it to skip a check.
#[test]
fn only_the_repo_of_a_tool_can_use_its_own_build() {
    let config = VALID.replacen("[python]\n", "[own_build]\nconga = \"cargo run --\"\n\n[python]\n", 1);
    let repo = repo(&config);
    let refused = "stan: stan.toml:7: this repo's Cargo.toml doesn't build conga\n";
    assert_eq!(explain_in(&repo, "").err, refused);
    let write = |path: &str, text: &str| fs::write(repo.path().join(path), text).unwrap();
    write("Cargo.toml", "[package]\nname = \"conga\"\n");
    assert_eq!(explain_in(&repo, "").err, refused, "a library");
    write("src/main.rs", "fn main() {}\n");
    assert_eq!(explain_in(&repo, "").err, "");
    write("Cargo.toml", "[package]\nname = \"notes\"\n");
    assert_eq!(explain_in(&repo, "").err, refused, "another program");
    write(
        "Cargo.toml",
        "[package]\nname = \"conga-cli\"\n\n[[bin]]\nname = \"conga\"\n",
    );
    assert_eq!(explain_in(&repo, "").err, "");
}

#[test]
fn releases_need_a_rust_program_of_the_repo() {
    let table = "[releases]\nbinary = \"notes\"\n\n";
    let releasing = |languages: &str, table: &str| {
        let head = format!("features = [\"releases\"]\nlanguages = [{languages}]");
        let config = VALID.replacen("languages = [\"python\"]", &head, 1);
        repo(&config.replacen("[python]\n", &format!("{table}[python]\n"), 1))
    };
    let run = explain_in(&releasing("\"python\"", table), "");
    let message = "releases needs rust in languages, because stan only knows how to release a Rust program";
    assert_eq!(run.err, format!("stan: stan.toml:3: {message}\n"));
    let both = "\"python\", \"rust\"";
    let run = explain_in(&releasing(both, ""), "");
    assert_eq!(run.err, "stan: stan.toml:3: releases needs a [releases] table\n");

    let repo = releasing(both, table);
    let refused = "stan: stan.toml:8: this repo's Cargo.toml doesn't build notes\n";
    assert_eq!(explain_in(&repo, "").err, refused);
    fs::write(repo.path().join("Cargo.toml"), "[[bin]]\nname = \"notes\"\n").unwrap();
    assert_eq!(explain_in(&repo, "").err, "");

    // Cargo also finds a program in src/bin by itself.
    let repo = releasing(both, table);
    fs::create_dir(repo.path().join("src/bin")).unwrap();
    fs::write(repo.path().join("src/bin/notes.rs"), "fn main() {}\n").unwrap();
    assert_eq!(explain_in(&repo, "").err, "");

    // It doesn't when the list gives that file another name.
    for (package, file) in [("notes", "src/main.rs"), ("notes-cli", "src/bin/notes.rs")] {
        let repo = releasing(both, table);
        fs::create_dir(repo.path().join("src/bin")).unwrap();
        fs::write(repo.path().join(file), "fn main() {}\n").unwrap();
        let listed = format!("[[bin]]\nname = \"jot\"\npath = \"./{file}\"\n");
        let manifest = format!("[package]\nname = \"{package}\"\n\n{listed}");
        fs::write(repo.path().join("Cargo.toml"), manifest).unwrap();
        assert_eq!(explain_in(&repo, "").err, refused, "{file}");
    }
}

/// Nothing would run the search for secrets then.
#[test]
fn secrets_need_a_place_to_run() {
    let message = "stan.toml:2: secrets needs hooks or ci as well, because one of those runs the search\n";
    assert_refused("preset =", "features = [\"secrets\"]\npreset =", message);
    for other in ["hooks", "ci"] {
        let features = format!("features = [\"secrets\", \"{other}\"]\npreset =");
        let run = explain_in(&repo(&VALID.replacen("preset =", &features, 1)), "");
        assert_eq!(run.err, "", "{other}");
    }
}

#[test]
fn an_unknown_feature_or_addon_is_refused() {
    let features = "`hooks`, `ci`, `agents`, `secrets`, `dependencies`, `releases`";
    let message = format!("stan.toml:2: unknown variant `hook`, expected one of {features}");
    assert_refused("preset =", "features = [\"hook\"]\npreset =", &message);
    let message = "stan.toml:2: unknown variant `doc`, expected `docs` or `cli`";
    assert_refused("preset =", "addons = [\"doc\"]\npreset =", message);
}

#[test]
fn a_glob_that_tools_read_in_different_ways_is_refused() {
    let good = ["src/a.py", "a.py", "src/gen/**", "**/gen/**", "**/a.py", "**/*_pb2.py"];
    for glob in good {
        let run = explain_in(&repo(&VALID.replace("src/gen/**", glob)), "");
        assert_eq!(run.err, "", "{glob}");
    }
    // A folder needs /** after it, and * only works at the start of a file name in any folder. With the last one, Ruff
    // would also skip every file in a folder such as test_data.
    let folders = ["src/gen", "src/gen/", "**"];
    let files = ["src/*.py", "*.py", "/src/a.py", "../a.py", "a'b.py", "**/test_*.py"];
    for glob in folders.into_iter().chain(files) {
        let message = format!("stan.toml:4: tools read '{glob}' in different ways; use ");
        assert_refused("src/gen/**", glob, &message);
    }
}

#[test]
fn versions_and_folders_need_the_right_form() {
    let not_stan = "stan.toml:1: '0.1' is not a stan version, such as 0.1.0\n";
    assert_refused(&format!("\"{VERSION}\""), "\"0.1\"", not_stan);
    // Ruff and ty don't know the last two.
    for version in ["3", "3.6", "3.16"] {
        let not_python = format!("stan.toml:7: '{version}' is not a Python version from 3.7 to 3.15\n");
        assert_refused("\"3.14\"", &format!("\"{version}\""), &not_python);
    }
    let not_folder = "stan.toml:8: '../src' is not a folder of the repo, such as src\n";
    assert_refused("\"src\"", "\"../src\"", not_folder);
    let not_tag = "stan.toml:7: 'a b' is not a build tag, such as integration\n";
    assert_refused("[python]\n", "[go]\ntags = [\"a b\"]\n\n[python]\n", not_tag);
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
