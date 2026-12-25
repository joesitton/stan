//! Releases of a Rust program: the files they bring, the first version, and the archive.

use std::collections::BTreeSet;
use std::process::Command;

use serde_json::{Value, json};
use stan::config::Language;
use toml::Table;

use crate::examples::{apply, config, mise};
use crate::hooks::script;
use crate::support::{Repo, Run, finish};

const WORKFLOW: &str = ".github/workflows/stan-release.yml";
const SETTINGS: &str = "release-please-config.json";
const VERSIONS: &str = ".release-please-manifest.json";
const TOOLCHAIN: &str = "rust-toolchain.toml";

/// Not every program can print its own version.
const PROGRAM: &str = "//! Greet someone.\n\nfn main() {\n    println!(\"hello\");\n}\n";

#[test]
fn releases_bring_their_own_files() {
    let repo = releasing("0.1.0");
    apply(&repo);
    let ignored = repo.read(".gitignore");
    assert!(ignored.contains("\ndist/\n"), "{ignored}");
    let checked = repo.stan(&["check"]);
    assert_eq!(checked.code, Some(0), "{}{}", checked.out, checked.err);
    for command in ["lint:actionlint", "lint:zizmor"] {
        let lint = mise(&repo, &["run", command]);
        assert_eq!(lint.code, Some(0), "{}{}", lint.out, lint.err);
    }

    // Without the feature, only the record of the last release stays.
    let config = repo.read("stan.toml").replace("\"ci\", \"releases\"", "\"ci\"");
    repo.write("stan.toml", &config);
    apply(&repo);
    for path in [WORKFLOW, SETTINGS] {
        assert!(!repo.has(path), "{path}");
    }
    assert!(repo.has(VERSIONS));
    let commands = repo.read(".config/mise/conf.d/stan.toml");
    assert!(!commands.contains("[tasks.package]"), "{commands}");
}

/// Without this file, a release would build with whichever Rust GitHub's machine has that day.
#[test]
fn releases_need_a_pinned_rust() {
    let repo = releasing("0.1.0");
    repo.remove(TOOLCHAIN);
    apply(&repo);
    let run = repo.stan(&["check", "--json"]);
    let expected = json!({ "problems": [{
        "kind": "missing",
        "path": TOOLCHAIN,
        "message": "Missing, so a release would build with whichever Rust GitHub has",
        "fix": "Create it, with a channel such as \"1.100\" and components = [\"clippy\", \"rustfmt\"] under [toolchain]",
    }] });
    assert_eq!(serde_json::from_str::<Value>(&run.out).unwrap(), expected);
    assert_eq!(run.code, Some(1));

    // rustup also reads the file under its old name.
    repo.write("rust-toolchain", "stable\n");
    assert_eq!(repo.stan(&["check"]).code, Some(0));

    // A repo without releases can leave the version to each machine.
    repo.remove("rust-toolchain");
    let config = repo.read("stan.toml").replace("\"ci\", \"releases\"", "\"ci\"");
    repo.write("stan.toml", &config);
    apply(&repo);
    assert_eq!(repo.stan(&["check"]).code, Some(0));
}

/// Release Please leaves a commit of any other type out of the changelog without a word.
#[test]
fn the_changelog_knows_every_type_of_commit() {
    let repo = releasing("0.1.0");
    apply(&repo);
    let settings: Value = serde_json::from_str(&repo.read(SETTINGS)).unwrap();
    let sections = settings["changelog-sections"].as_array().unwrap().iter();
    let known: BTreeSet<&str> = sections.map(|section| section["type"].as_str().unwrap()).collect();
    let committed: Table = repo.read("committed.toml").parse().unwrap();
    let allowed = committed["allowed_types"].as_array().unwrap().iter();
    let allowed: BTreeSet<&str> = allowed.map(|name| name.as_str().unwrap()).collect();
    assert_eq!(known, allowed);
}

/// Release Please proposes 0.1.0 after 0.0.0, whatever Cargo.toml says, and the next version after any other one.
#[test]
fn the_first_version_depends_on_what_was_released() {
    let cases = [
        ("0.1.0", None, "0.0.0"),
        ("0.0.3", None, "0.0.0"),
        ("0.1.0", Some("nightly"), "0.0.0"),
        ("0.1.0", Some("v0.1.0"), "0.1.0"),
        ("0.1.0", Some("0.1.0"), "0.1.0"),
        // Named after the program, and after its package.
        ("0.1.0", Some("notes-v0.1.0"), "0.1.0"),
        ("0.1.0", Some("notes-cli-v0.1.0"), "0.1.0"),
        ("0.1.0", Some("v0.1"), "0.1.0"),
        // Neither of these is a release of this program.
        ("0.1.0", Some("nightly-2026.12.25"), "0.0.0"),
        ("0.1.0", Some("core-v0.4.0"), "0.0.0"),
        ("0.3.0", None, "0.3.0"),
    ];
    let mut wrong = Vec::new();
    for (version, tag, expected) in cases {
        let repo = releasing(version);
        let manifest = repo.read("Cargo.toml").replace("\"notes\"", "\"notes-cli\"");
        let program = "\n[[bin]]\nname = \"notes\"\npath = \"src/main.rs\"\n";
        repo.write("Cargo.toml", &(manifest + program));
        if let Some(tag) = tag {
            repo.track();
            let identity = ["-c", "user.name=Test", "-c", "user.email=test@example.com"];
            let commit = ["commit", "--quiet", "--message", "feat: start"];
            run(&repo, "git", &[&identity[..], &commit].concat());
            run(&repo, "git", &["tag", tag]);
        }
        apply(&repo);
        let written = repo.read(VERSIONS);
        if written != format!("{{\n  \".\": \"{expected}\"\n}}\n") {
            wrong.push(format!("{version} {tag:?}: {written}"));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[test]
fn the_versions_of_release_please_are_left_alone() {
    let repo = releasing("0.1.0");
    let own = "{\".\":\"0.2.0\"}";
    repo.write(VERSIONS, own);
    apply(&repo);
    assert_eq!(repo.read(VERSIONS), own);
    let again = repo.stan(&["apply", "--yes"]);
    assert_eq!(again.out, "ok  Every file matches stan.toml.\n");
}

/// The workflow runs the same command on four kinds of machines.
#[test]
fn package_builds_an_archive_for_this_machine() {
    let repo = releasing("0.1.0");
    apply(&repo);
    let package = mise(&repo, &["run", "package"]);
    assert_eq!(package.code, Some(0), "{}{}", package.out, package.err);

    let about = run(&repo, "rustc", &["-vV"]).out;
    let target = about.lines().find_map(|line| line.strip_prefix("host: ")).unwrap();
    let archive = format!("dist/notes-{target}.tar.gz");
    assert_eq!(run(&repo, "tar", &["-tzf", &archive]).out, "LICENSE\nnotes\n");
    let checksum = repo.read(&format!("{archive}.sha256"));
    assert!(checksum.ends_with(&format!("  notes-{target}.tar.gz\n")), "{checksum}");

    for (tag, code) in [("v0.1.0", 0), ("v0.2.0", 1)] {
        let checked = script(&repo, WORKFLOW, "Check the version", &[("TAG", tag)]);
        assert!(!checked.err.contains("error"), "{tag}: {}", checked.err);
        assert_eq!(checked.code, Some(code), "{tag}: {}{}", checked.out, checked.err);
    }
}

/// A repo with a Rust program that wants releases, before stan writes its files.
pub fn releasing(version: &str) -> Repo {
    let features = "features = [\"ci\", \"releases\"]\n";
    let config = config(&[Language::Rust]);
    let package = format!("name = \"notes\"\nversion = \"{version}\"\n");
    Repo::new(&[
        (
            "stan.toml",
            &format!("{features}{config}\n[releases]\nbinary = \"notes\"\n"),
        ),
        ("Cargo.toml", &format!("[package]\n{package}edition = \"2024\"\n")),
        ("Cargo.lock", &format!("version = 4\n\n[[package]]\n{package}")),
        // The Rust that the machine most likely has, so that the tests download none.
        (TOOLCHAIN, "[toolchain]\nchannel = \"stable\"\n"),
        ("src/main.rs", PROGRAM),
        ("LICENSE", "Do what you want.\n"),
    ])
}

/// Run a program in the repo that has to work.
#[track_caller]
fn run(repo: &Repo, program: &str, arguments: &[&str]) -> Run {
    let run = finish(Command::new(program).args(arguments).current_dir(repo.root()));
    assert_eq!(run.code, Some(0), "{program}: {}", run.err);
    run
}
