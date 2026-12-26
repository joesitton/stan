//! The built-in rules, proven on code: the real tools run with the settings stan generates.

use std::collections::BTreeSet;
use std::fs::{self, Permissions};
use std::os::unix::fs::{PermissionsExt, symlink};
use std::path::Path;
use std::process::Command;
use std::sync::OnceLock;

use stan::config::Language;
use stan::rules::{self, Enforcement, Example, Rule};

use crate::hooks::is_about_messages;
use crate::snippets::SNIPPETS;
use crate::support::{Repo, Run, VERSION, finish};

/// The tables of every language. A repo only uses those that `languages` names.
const TABLES: &str = r#"
[python]
version = "3.14"
source = ["src", "tests"]

[typescript]
runner = "bun"
"#;

const SETUPS: [Setup; 4] = [
    Setup {
        language: Language::Python,
        extension: "py",
        files: &[
            (
                "pyproject.toml",
                r#"[project]
name = "examples"
version = "0.1.0"
requires-python = ">=3.14"
"#,
            ),
            // Some rules leave tests alone, so no tool should report these two files.
            ("src/test_limits.py", "LIMIT = 1\n"),
            (
                "tests/test_order.py",
                r#"def test_order():
    """The smaller number comes first."""
    assert sorted([2, 1]) == [1, 2]
"#,
            ),
        ],
        install: &["exec", "--", "uv", "lock"],
    },
    Setup {
        language: Language::Typescript,
        extension: "ts",
        files: &[
            (
                "package.json",
                r#"{
  "name": "examples",
  "private": true,
  "type": "module",
  "devDependencies": { "@types/bun": "^1.2.0", "typescript": "^5.9.0" }
}
"#,
            ),
            (
                "tsconfig.json",
                r#"{
  "extends": "./tsconfig.stan.json",
  "compilerOptions": {
    "target": "ES2022",
    "module": "ESNext",
    "moduleResolution": "Bundler",
    "types": ["bun"],
    "noEmit": true,
    "skipLibCheck": true,
  },
  "include": ["src"],
}
"#,
            ),
            // For the example that imports a file of its own repo.
            (
                "src/names.ts",
                r#"// Shorten names.

export function initial(name: string): string {
  return name.charAt(0)
}
"#,
            ),
        ],
        install: &["exec", "--", "bun", "install"],
    },
    Setup {
        language: Language::Go,
        extension: "go",
        files: &[
            // The newest version that stan's Go knows, so that no example teaches what modernize would replace.
            (
                "go.mod",
                r"module example.com/notes

go 1.27.0

require github.com/stretchr/testify v1.11.1
",
            ),
            // For the examples that import a package of their own module.
            (
                "names/names.go",
                r#"// Package names cleans names.
package names

import "strings"

// Clean removes the space around a name.
func Clean(name string) string {
	return strings.TrimSpace(name)
}
"#,
            ),
        ],
        install: &["exec", "--", "go", "mod", "tidy"],
    },
    Setup {
        language: Language::Rust,
        extension: "rs",
        files: &[
            (
                "Cargo.toml",
                "[package]\nname = \"examples\"\nversion = \"0.1.0\"\nedition = \"2024\"\n",
            ),
            (
                "Cargo.lock",
                "version = 4\n\n[[package]]\nname = \"examples\"\nversion = \"0.1.0\"\n",
            ),
        ],
        install: &["exec", "--", "cargo", "fetch", "--locked"],
    },
];

/// Set once this run of the tests has installed the tools.
static INSTALLED: OnceLock<()> = OnceLock::new();

/// What a repo in one language needs, besides stan's files, before its commands work.
struct Setup {
    language: Language,
    /// The ending of its source files.
    extension: &'static str,
    files: &'static [(&'static str, &'static str)],
    /// What mise runs to write the lockfile.
    install: &'static [&'static str],
}

/// A place that a tool reports.
struct Finding {
    tool: String,
    path: String,
    line: usize,
    /// Ruff's code, Biome's category, the Go linter's name or the custom rule's id. It means nothing for the other
    /// tools, which check one thing each.
    code: String,
}

impl Setup {
    /// The parts of a rule that lint or the type check runs for this language.
    fn parts<'r>(&self, rule: &'r Rule) -> impl Iterator<Item = &'r Enforcement> {
        self.own_parts(rule).filter(|part| !is_proven_elsewhere(part))
    }

    /// The parts of a rule that are about this language.
    fn own_parts<'r>(&self, rule: &'r Rule) -> impl Iterator<Item = &'r Enforcement> {
        // A part doesn't name its language when the rule's folder already does.
        let is_own = rule.is_shared() || rule.folder() == self.language.name();
        let is_about = |part: &&Enforcement| {
            let languages = part.languages();
            languages.is_empty() || languages.contains(&self.language)
        };
        rule.enforce.iter().filter(move |part| is_own && is_about(part))
    }

    /// The examples in this language, each with a name for its file.
    fn examples<'r>(&self, rule: &'r Rule, kind: &str) -> Vec<(String, &'r Example)> {
        let examples = if kind == "bad" { &rule.bad } else { &rule.good };
        let own = examples
            .iter()
            .enumerate()
            .filter(|(_, example)| example.language == self.language.name());
        let id = rule.id.replace(['/', '-'], "_");
        own.map(|(index, example)| (format!("{id}_{kind}_{}", index + 1), example))
            .collect()
    }

    /// A repo that stan has set up, with every example in its own file in a folder.
    fn repo(&self, rules: &[Rule], folder: &str) -> Repo {
        let repo = Repo::new(self.files);
        repo.write("stan.toml", &config(&[self.language]));
        let mut modules = Vec::new();
        for rule in rules {
            for (name, example) in ["bad", "good"].iter().flat_map(|kind| self.examples(rule, kind)) {
                let path = match self.language {
                    // Every example is a package, and Go wants one package in each folder.
                    Language::Go => format!("{folder}/{name}/{name}"),
                    _ => format!("{folder}/{name}"),
                };
                repo.write(&format!("{path}.{}", self.extension), &example.code);
                modules.push(format!("#[path = \"../{path}.rs\"]\npub mod {name};\n"));
            }
        }
        if self.language == Language::Rust {
            // Cargo only compiles a file that a mod line leads to, and rustfmt wants those in order.
            modules.sort();
            repo.write("src/lib.rs", &format!("//! The examples.\n\n{}", modules.concat()));
        }
        apply(&repo);
        repo
    }
}

impl Finding {
    /// The file's name without its folder and extension.
    fn file(&self) -> &str {
        let name = Path::new(&self.path).file_stem();
        name.and_then(|name| name.to_str()).expect("a file has a name")
    }
}

#[test]
fn every_rule_reports_its_bad_examples_and_no_tool_reports_a_good_one() {
    let rules = rules::load().unwrap();
    let mut mistakes = Vec::new();
    for setup in &SETUPS {
        let repo = setup.repo(&rules, "src");
        let installed = mise(&repo, setup.install);
        assert_eq!(installed.code, Some(0), "{}", installed.err);
        let mut findings = run(&repo, &["run", "lint"]);
        findings.extend(run(&repo, &["run", "--output", "prefix", "typecheck"]));

        // No tool here can report the bad examples of a rule without any other part.
        let is_left_out = |rule: &&Rule| setup.own_parts(rule).next().is_some() && setup.parts(rule).next().is_none();
        for rule in rules.iter().filter(|rule| !is_left_out(rule)) {
            let bad = setup.examples(rule, "bad");
            let is_reported = |part: &Enforcement, file: &str| {
                let mut own = findings.iter().filter(|finding| finding.file() == file);
                own.any(|finding| reports(rule, part, finding))
            };
            for (file, _) in &bad {
                if !setup.parts(rule).any(|part| is_reported(part, file)) {
                    mistakes.push(format!("{file}: not reported by its own rule"));
                }
            }
            for part in setup.parts(rule) {
                if !bad.iter().any(|(file, _)| is_reported(part, file)) {
                    let language = setup.language.name();
                    mistakes.push(format!("{}: {} reports no bad {language}", rule.id, part.tool()));
                }
                let is_proven = |name: &String| {
                    let mut own = findings.iter().filter(|finding| finding.code == *name);
                    own.any(|finding| bad.iter().any(|(file, _)| finding.file() == file))
                };
                let unproven = go_tools(part).iter().filter(|name| !is_proven(name));
                mistakes.extend(unproven.map(|name| format!("{}: {name} reports no bad example", rule.id)));
            }
        }
        for finding in findings.iter().filter(|finding| !finding.path.contains("_bad_")) {
            mistakes.push(format!(
                "{}: reported by {} ({})",
                finding.path, finding.tool, finding.code
            ));
        }
    }
    assert!(mistakes.is_empty(), "{}", mistakes.join("\n"));
}

/// The tests only look at the languages they know, so an example in any other one would prove nothing. What only a
/// reviewer judges can be something else than code.
#[test]
fn every_example_is_in_a_language_that_is_tested() {
    let languages = SETUPS.map(|setup| setup.language.name());
    let with_text = [&languages[..], &["console", "markdown", "text"]].concat();
    for rule in rules::load().unwrap() {
        let is_judged = |part: &Enforcement| matches!(part, Enforcement::Reviewer { .. });
        let known = match rule.folder() {
            "github" => &["yaml"][..],
            _ if is_about_messages(&rule) => &["text"],
            _ if rule.enforce.iter().all(is_judged) => &with_text,
            _ => &languages,
        };
        for example in rule.bad.iter().chain(&rule.good) {
            assert!(known.contains(&example.language.as_str()), "{}", rule.id);
        }
    }
}

/// Some tools skip a folder that starts with a dot, unless they are told not to.
#[test]
fn every_lint_rule_also_checks_hidden_folders() {
    let rules = rules::load().unwrap();
    let mut silent = Vec::new();
    for setup in &SETUPS {
        let findings = run(&setup.repo(&rules, ".github/scripts"), &["run", "lint"]);
        for rule in &rules {
            // ty and tsc are told which folders to check. Go itself leaves these folders out.
            let is_left_out = |part: &&Enforcement| {
                matches!(part, Enforcement::Ty | Enforcement::Tsc { .. }) || part.tool().starts_with("golangci")
            };
            let parts = setup.parts(rule).filter(|part| !is_left_out(part));
            let missing = parts.filter(|part| !findings.iter().any(|finding| reports(rule, part, finding)));
            silent.extend(missing.map(|part| format!("{}: {}", rule.id, part.tool())));
        }
    }
    assert!(silent.is_empty(), "{}", silent.join("\n"));
}

/// git lists the files for complexipy. Without that list nothing is checked, which must not look like clean code.
#[test]
fn the_complexity_check_fails_when_git_cannot_list_the_files() {
    let repo = Repo::new(&[("stan.toml", &config(&[Language::Python]))]);
    apply(&repo);
    let without_files = mise(&repo, &["run", "lint:complexipy"]);
    assert_eq!(without_files.code, Some(0), "{}", without_files.err);

    fs::remove_dir_all(repo.root().join(".git")).unwrap();
    let without_git = mise(&repo, &["run", "lint:complexipy"]);
    assert!(without_git.err.contains("not a git repository"), "{}", without_git.err);
    assert_ne!(without_git.code, Some(0));
}

/// Biome also checks its own config, so that has to be free of findings too.
#[test]
fn biome_follows_the_excludes_and_exceptions() {
    let exceptions = r#"
[[exception]]
rule = "typescript/likely-bugs"
paths = ["legacy/**"]
reason = "Old code that nobody changes."

[[exception]]
rule = "typescript/no-explicit-any"
paths = ["loose/**"]
reason = "Wraps an API without types."

[[exception]]
rule = "typescript/format"
paths = ["table/**"]
reason = "Tables that are lined up by hand."
"#;
    let exclude = r#"exclude = ["src/gen/**", "**/build/**", "src/one.ts", "**/*_pb.ts"]"#;
    let config = format!("{exclude}\n{}{exceptions}", config(&[Language::Typescript]));
    let excluded = ["src/gen/deep/a.ts", "src/build/a.ts", "src/one.ts", "src/api_pb.ts"];
    let checked = ["legacy/a.ts", "loose/a.ts", "table/a.ts", "other/src/gen/a.ts"];

    let (any, bug, format) = ("lint/suspicious/noExplicitAny", "lint/suspicious/noDebugger", "format");
    let expected = [
        ("legacy/a.ts", any),
        ("legacy/a.ts", format),
        ("loose/a.ts", bug),
        ("loose/a.ts", format),
        ("other/src/gen/a.ts", any),
        ("other/src/gen/a.ts", bug),
        ("other/src/gen/a.ts", format),
        ("table/a.ts", any),
        ("table/a.ts", bug),
    ];
    let expected = expected.map(|(path, code)| (path.to_owned(), code.to_owned()));
    let paths = [excluded, checked].concat();
    assert_eq!(biome_findings(&config, &paths), BTreeSet::from(expected));
}

#[test]
fn ast_grep_follows_the_excludes_and_exceptions() {
    let exception =
        "\n[[exception]]\nrule = \"python/structured-concurrency\"\npaths = [\"legacy/**\"]\nreason = \"Old code.\"\n";
    let config = format!("exclude = [\"src/gen/**\"]\n{}{exception}", config(&[Language::Python]));
    let repo = Repo::new(&[("stan.toml", &config)]);
    for path in ["src/gen/a.py", "legacy/a.py", "src/a.py"] {
        repo.write(path, "asyncio.gather()\nasyncio.wait_for(call(), 5)\n");
    }
    apply(&repo);
    let findings = run(&repo, &["run", "--output", "prefix", "lint:ast-grep"]);
    let found: BTreeSet<_> = findings
        .iter()
        .map(|finding| (finding.path.as_str(), finding.code.as_str()))
        .collect();
    let expected = [
        ("legacy/a.py", "asyncio-timeout"),
        ("src/a.py", "asyncio-timeout"),
        ("src/a.py", "structured-concurrency"),
    ];
    assert_eq!(found, BTreeSet::from(expected));
}

/// golangci-lint would also skip a file that says it is generated, but anyone can write that.
#[test]
fn golangci_lint_follows_the_excludes_and_exceptions() {
    let exceptions = r#"
[[exception]]
rule = "go/security"
paths = ["legacy/**", "**/old.go"]
reason = "Old code that nobody changes."

[[exception]]
rule = "go/format"
paths = ["table/a.go"]
reason = "Tables that are lined up by hand."
"#;
    let exclude = r#"exclude = ["internal/gen/**", "**/build/**", "one/a.go", "**/*_pb.go"]"#;
    let config = format!("{exclude}\n{}{exceptions}", config(&[Language::Go]));
    let repo = Repo::new(&[
        ("stan.toml", &config),
        ("go.mod", "module example.com/sums\n\ngo 1.25.0\n"),
    ]);
    let code = "// Package sums compares files.\npackage sums\n\nimport \"crypto/md5\"\n\n// Sum returns a checksum.\nfunc Sum(text []byte) [16]byte {\n\n\treturn md5.Sum(text)\n}\n";
    let excluded = ["internal/gen/deep/a.go", "deep/build/a.go", "one/a.go", "api/api_pb.go"];
    let checked = ["legacy/a.go", "deep/old.go", "table/a.go", "other/internal/gen/a.go"];
    for path in excluded.into_iter().chain(checked) {
        repo.write(path, code);
    }
    let marked = "// Code generated by hand. DO NOT EDIT.\n\n".to_owned() + code;
    repo.write("marked/a.go", &marked);
    apply(&repo);
    // A run ignores a setting it doesn't know, and this doesn't.
    let verified = mise(&repo, &["exec", "--", "golangci-lint", "config", "verify"]);
    assert_eq!(verified.code, Some(0), "{}", verified.err);

    let reported = |command, code: &str| -> BTreeSet<String> {
        let findings = run(&repo, &["run", "--output", "prefix", command]).into_iter();
        let own = findings.filter(|finding| finding.code.ends_with(code));
        own.map(|finding| finding.path).collect()
    };
    let paths = |paths: &[&str]| BTreeSet::from_iter(paths.iter().map(|&path| path.to_owned()));
    let insecure = paths(&["marked/a.go", "other/internal/gen/a.go", "table/a.go"]);
    assert_eq!(reported("lint:golangci-lint", "gosec"), insecure);
    let unformatted = paths(&["deep/old.go", "legacy/a.go", "marked/a.go", "other/internal/gen/a.go"]);
    assert_eq!(reported("lint:golangci-lint", "gofumpt"), unformatted);
    assert_eq!(reported("lint:golangci-format", ""), unformatted);
}

/// Biome recommends noExplicitAny as well, so leaving out stan's own rule for it isn't enough.
#[test]
fn a_biome_rule_that_is_off_everywhere_is_not_reported() {
    let exception = "\n[[exception]]\nrule = \"typescript/no-explicit-any\"\nreason = \"A prototype.\"\n";
    let config = config(&[Language::Typescript]) + exception;
    let expected = ["format", "lint/suspicious/noDebugger"].map(|code| ("src/a.ts".to_owned(), code.to_owned()));
    assert_eq!(biome_findings(&config, &["src/a.ts"]), BTreeSet::from(expected));
}

/// tsc itself passes when its settings keep it away from the code, wherever they come from.
#[test]
fn typecheck_fails_when_tsc_skips_a_file() {
    let [_, setup, ..] = &SETUPS;
    let repo = Repo::new(setup.files);
    // Only the files below count here.
    repo.remove("src/names.ts");
    let config = format!("exclude = [\"src/gen/**\"]\n{}", config(&[Language::Typescript]));
    repo.write("stan.toml", &config);
    // In the second name, the accent is a character of its own.
    let paths = ["src/a.ts", "src/cafe\u{301}.ts", "src/größe b.ts", "src/gen/c.ts"];
    for path in paths {
        repo.write(path, "// A sample.\n\nexport const a = 1\n");
    }
    let app = r#"{ "compilerOptions": { "composite": true }, "include": ["../src"] }"#;
    repo.write("app/tsconfig.json", app);
    apply(&repo);
    let installed = mise(&repo, setup.install);
    assert_eq!(installed.code, Some(0), "{}", installed.err);

    let own = &paths[..3];
    // What a base config says, what tsconfig.json adds to it, and the files that tsc then skips.
    let cases = [
        ("", r#""include": ["src"]"#, &[][..]),
        (
            "",
            r#""files": ["src/a.ts", "src/größe b.ts", "src/cafe\u0301.ts"]"#,
            &[],
        ),
        (r#""include": ["src"]"#, r#""files": []"#, &[]),
        ("", r#""files": []"#, own),
        ("", r#""files": [], "references": [{ "path": "./app" }]"#, own),
        (r#""files": []"#, r#""exclude": []"#, own),
        ("", r#""include": ["src"], "exclude": ["src/a.ts"]"#, &own[..1]),
    ];
    let configure = |base: &str, files: &str| {
        repo.write("base.json", &format!("{{ {base} }}"));
        let extends = r#""extends": ["./base.json", "./tsconfig.stan.json"]"#;
        let options = r#""compilerOptions": { "noEmit": true, "types": [] }"#;
        repo.write("tsconfig.json", &format!("{{ {extends}, {options}, {files} }}"));
    };
    for (base, files, skipped) in cases {
        configure(base, files);
        assert_eq!(skipped_files(&repo), skipped, "{base} {files}");
    }

    // Even when include names it, tsc leaves out a .d.ts file next to a .ts file. The message has to name what helps.
    repo.write("src/a.d.ts", "// A sample.\n\nexport declare const b: number\n");
    configure("", r#""include": ["src", "src/a.d.ts"]"#);
    assert_eq!(skipped_files(&repo), ["src/a.d.ts"]);
    configure("", r#""include": ["src"], "files": ["src/a.d.ts"]"#);
    assert!(skipped_files(&repo).is_empty());
}

/// go build itself passes when Go leaves out a file, for whatever reason.
#[test]
fn typecheck_fails_when_go_skips_a_file() {
    let config = format!("exclude = [\"deep/testdata/**\"]\n{}", config(&[Language::Go]));
    let module = "module example.com/sample\n\ngo 1.27.0\n\nignore ./hidden\n\nrequire example.com/dep v1.0.0\n";
    let vendored = "# example.com/dep v1.0.0\n## explicit; go 1.27.0\nexample.com/dep\n";
    let repo = Repo::new(&[
        ("stan.toml", &config),
        ("go.mod", module),
        ("vendor/modules.txt", vendored),
        ("vendor/example.com/dep/dep.go", "package dep\n"),
        ("deep/testdata/a.go", "package sample\n"),
        (
            "a.go",
            "// Package sample is a sample.\npackage sample\n\nimport _ \"example.com/dep\"\n",
        ),
        ("a_test.go", "// Tests from inside.\n\npackage sample\n"),
        ("outside_test.go", "// Tests from outside.\n\npackage sample_test\n"),
        ("größe.go", "// A name that isn't ASCII.\n\npackage sample\n"),
        ("run_windows.go", "// For another system.\n\npackage sample\n"),
    ]);
    // On any machine, Go finds nothing to build in most of these.
    for system in ["darwin", "linux", "windows", "amd64", "arm64", "linux_amd64"] {
        let code = "// Package sample is a sample.\npackage sample\n";
        repo.write(&format!("only/{system}/a_{system}.go"), code);
    }
    let skipped = [
        ".github/scripts/a.go",
        "_old/a.go",
        "_single.go",
        "hidden/a.go",
        "testdata/a.go",
    ];
    for path in skipped {
        repo.write(path, "// Package sample is a sample.\npackage sample\n");
    }
    let slow = "//go:build integration\n\n// Slow tests.\n\npackage slow\n";
    repo.write("slow/slow_test.go", slow);
    apply(&repo);
    let mut expected = [&skipped[..], &["slow/slow_test.go"]].concat();
    expected.sort_unstable();
    assert_eq!(skipped_files(&repo), expected);

    // Nobody has to say anything about a vendor folder, which holds other people's code.
    for path in skipped {
        repo.remove(path);
    }
    repo.write("stan.toml", &(config + "\n[go]\ntags = [\"integration\"]\n"));
    apply(&repo);
    assert!(skipped_files(&repo).is_empty());
    let lint = mise(&repo, &["run", "lint"]);
    assert_eq!(lint.code, Some(0), "{}{}", lint.out, lint.err);
}

#[test]
fn go_files_with_a_listed_build_tag_are_checked() {
    let test = "//go:build integration\n\n// Slow tests.\n\npackage sample\n\nimport (\n\t\"os\"\n\t\"testing\"\n)\n\nfunc TestSlow(t *testing.T) {\n\tos.Remove(\"a\")\n\tt.Fatal(\"slow\")\n}\n";
    let repo = Repo::new(&[
        ("go.mod", "module example.com/sample\n\ngo 1.27.0\n"),
        ("a.go", "// Package sample is a sample.\npackage sample\n"),
        ("slow_test.go", test),
    ]);
    for (table, is_checked) in [("", false), ("\n[go]\ntags = [\"slow\", \"integration\"]\n", true)] {
        repo.write("stan.toml", &(config(&[Language::Go]) + table));
        apply(&repo);
        let findings = run(&repo, &["run", "--output", "prefix", "lint:golangci-lint"]);
        let is_linted = findings.iter().any(|finding| finding.code == "errcheck");
        assert_eq!(is_linted, is_checked, "lint with {table:?}");
        let test = mise(&repo, &["run", "test"]);
        assert_eq!(test.code != Some(0), is_checked, "{}{}", test.out, test.err);
        let commands = repo.read(".config/mise/conf.d/stan.toml");
        assert_eq!(commands.contains("go build -tags slow,integration "), is_checked);
    }
}

/// cargo check itself passes when no mod line leads to a file.
#[test]
fn typecheck_fails_when_cargo_skips_a_file() {
    let [.., setup] = &SETUPS;
    let repo = Repo::new(setup.files);
    let config = format!("exclude = [\"tests/fixtures/**\"]\n{}", config(&[Language::Rust]));
    repo.write("stan.toml", &config);
    let modules = "#[path = \"../shared/größe b.rs\"]\npub mod b;\n#[cfg(windows)]\npub mod other_system;\n";
    // Cargo does read this one, but rustfmt doesn't follow the line.
    let generated = "#[rustfmt::skip] // generated\npub mod generated;\n";
    repo.write("src/lib.rs", &format!("//! A sample.\n\n{modules}{generated}"));
    repo.write("examples/run.rs", "//! A sample.\n\nfn main() {}\n");
    repo.write("build.rs", "//! A sample.\n\nfn main() {}\n");
    let others = [
        "shared/größe b.rs",
        "src/other_system.rs",
        "tests/a.rs",
        "tests/fixtures/c.rs",
    ];
    let skipped = ["src/generated.rs", "src/orphan.rs"];
    for path in [&others[..], &skipped].concat() {
        repo.write(path, "//! A sample.\n");
    }
    apply(&repo);
    assert_eq!(skipped_files(&repo), skipped);
    // The message has to name both causes, because a mod line does lead to the first file.
    let shown = mise(&repo, &["run", "typecheck"]).out;
    assert!(shown.contains("#[rustfmt::skip]"), "{shown}");

    repo.remove("src/orphan.rs");
    repo.write(
        "stan.toml",
        &config.replace("[\"tests", "[\"src/generated.rs\", \"tests"),
    );
    apply(&repo);
    assert!(skipped_files(&repo).is_empty());
}

/// Clippy only looks at the code of the features that are on.
#[test]
fn rust_code_behind_a_feature_is_checked() {
    let [.., setup] = &SETUPS;
    let repo = Repo::new(setup.files);
    repo.write("stan.toml", &config(&[Language::Rust]));
    let manifest = repo.read("Cargo.toml");
    repo.write("Cargo.toml", &format!("{manifest}\n[features]\nextra = []\n"));
    let count = "pub fn has_notes(notes: &[String]) -> bool {\n    notes.len() > 0\n}\n";
    apply(&repo);
    for condition in ["feature = \"extra\"", "not(feature = \"extra\")"] {
        let code = format!("//! Count notes.\n\n/// Say whether there are any.\n#[cfg({condition})]\n{count}");
        repo.write("src/lib.rs", &code);
        let findings = run(&repo, &["run", "--output", "prefix", "lint:clippy"]);
        assert!(findings.iter().any(|finding| finding.code == "warnings"), "{condition}");
    }
}

/// A wrapper gets the compiler's arguments, and can add some of its own.
#[test]
fn a_compiler_wrapper_does_not_silence_clippy() {
    let [.., setup] = &SETUPS;
    let repo = Repo::new(setup.files);
    repo.write("stan.toml", &config(&[Language::Rust]));
    repo.write(".cargo/config.toml", "[build]\nrustc-wrapper = \"./quiet.sh\"\n");
    repo.write("quiet.sh", "#!/bin/sh\nexec \"$@\" --cap-lints allow\n");
    fs::set_permissions(repo.root().join("quiet.sh"), Permissions::from_mode(0o755)).unwrap();
    let code = "//! Count notes.\n\n/// Say whether there are any.\npub fn has_notes(notes: &[String]) -> bool {\n    notes.len() > 0\n}\n";
    repo.write("src/lib.rs", code);
    apply(&repo);
    let findings = run(&repo, &["run", "--output", "prefix", "lint:clippy"]);
    assert!(findings.iter().any(|finding| finding.code == "warnings"));
}

/// conga knows plain JavaScript too, but stan's rules are only for TypeScript.
#[test]
fn plain_javascript_is_left_alone() {
    let repo = Repo::new(&[("stan.toml", &config(&[Language::Typescript]))]);
    let code =
        "function polite(name) {\n  return name;\n}\n\nexport function greet(name) {\n  return polite(name);\n}\n";
    let paths = ["tool.config.js", "src/a.jsx", "src/a.mjs", "src/a.cjs"];
    for path in paths {
        repo.write(path, code);
    }
    apply(&repo);
    let lint = mise(&repo, &["run", "lint"]);
    assert_eq!(lint.code, Some(0), "{}{}", lint.out, lint.err);
    let format = mise(&repo, &["run", "format"]);
    assert_eq!(format.code, Some(0), "{}{}", format.out, format.err);
    for path in paths {
        assert_eq!(repo.read(path), code, "{path}");
    }
}

/// A tool that never started must not look like one that found nothing.
#[test]
#[should_panic(expected = "no-such-tool")]
fn a_tool_that_does_not_start_stops_the_test() {
    let extra = "\n[commands]\nlint_extra = [\"no-such-tool\"]\n";
    let repo = Repo::new(&[("stan.toml", &(config(&[]) + extra))]);
    apply(&repo);
    run(&repo, &["run", "lint"]);
}

#[test]
fn every_custom_rule_reports_the_right_lines_of_its_snippets() {
    let languages = SETUPS.map(|setup| setup.language);
    let repo = Repo::new(&[("stan.toml", &config(&languages))]);
    for (path, _, code) in SNIPPETS {
        repo.write(path, code);
    }
    apply(&repo);
    let findings = run(&repo, &["run", "--output", "prefix", "lint:ast-grep"]);
    let is_marker = |line: &str| ["# reported", "// reported"].contains(&line.trim());
    let mut mistakes = Vec::new();
    for (path, rule, code) in SNIPPETS {
        let lines: Vec<&str> = code.lines().collect();
        let own = findings
            .iter()
            .filter(|finding| finding.path == path && finding.code == rule);
        let reported: BTreeSet<usize> = own.map(|finding| finding.line).collect();
        for (index, line) in lines.iter().enumerate() {
            let is_marked = !is_marker(line) && line.ends_with("// reported");
            let is_wanted = is_marked || index > 0 && is_marker(lines[index - 1]);
            let number = index + 1;
            if is_wanted != reported.contains(&number) {
                let what = if is_wanted { "misses" } else { "reports" };
                mistakes.push(format!("{rule} {what} {path}:{number}: {}", line.trim()));
            }
        }
    }
    assert!(mistakes.is_empty(), "{}", mistakes.join("\n"));
}

/// A stan.toml for these languages, with the tables of every language.
pub fn config(languages: &[Language]) -> String {
    let names: Vec<&str> = languages.iter().map(|language| language.name()).collect();
    format!("version = \"{VERSION}\"\npreset = \"base\"\nlanguages = {names:?}\n{TABLES}")
}

pub fn apply(repo: &Repo) {
    let applied = repo.stan(&["apply", "--yes"]);
    assert_eq!(applied.code, Some(0), "{}", applied.err);
}

/// Run mise with the real tools.
pub fn mise(repo: &Repo, arguments: &[&str]) -> Run {
    let mut mise = Command::new("mise");
    mise.args(arguments);
    finish(&mut with_tools(repo, mise))
}

/// Let a program in the repo use the real tools.
pub fn with_tools(repo: &Repo, command: Command) -> Command {
    INSTALLED.get_or_init(install_tools);
    repo.with_shared_tools(command)
}

/// The tests for hooks prove the first two, because lint doesn't run them. Nobody can prove a question.
fn is_proven_elsewhere(part: &Enforcement) -> bool {
    matches!(
        part,
        Enforcement::Betterleaks | Enforcement::Committed { .. } | Enforcement::Reviewer { .. }
    )
}

/// What the tools report when mise runs one of the repo's commands.
fn run(repo: &Repo, arguments: &[&str]) -> Vec<Finding> {
    let run = mise(repo, arguments);
    let output = run.out + &run.err;
    // Only shown when the test fails.
    println!("{output}");
    // The shell's exit code for a program it can't find.
    let is_missing = run.code == Some(127) || output.contains("exited with status 127");
    assert!(!is_missing, "a tool didn't start: {output}");
    findings_in(&output)
}

/// Read what `mise run` prints. Each line starts with the name of its command in brackets.
fn findings_in(output: &str) -> Vec<Finding> {
    let mut findings = Vec::new();
    let mut custom_rule = "";
    let mut lint = "";
    for line in output.lines() {
        let Some((command, text)) = line.strip_prefix('[').and_then(|line| line.split_once("] ")) else {
            continue;
        };
        // ast-grep prints the rule's id on a line above the place.
        if let Some(rest) = text.strip_prefix("error[") {
            custom_rule = rest.split(']').next().unwrap_or_default();
        }
        // Clippy also says above the place what is wrong, but not always which lint that is.
        if let Some(message) = text.strip_prefix("error: ") {
            lint = match message {
                _ if message.contains("cognitive complexity") => "clippy::cognitive_complexity",
                _ if message.contains("`unsafe`") => "unsafe_code",
                _ => "warnings",
            };
        }
        let second = text.split(' ').nth(1).unwrap_or_default();
        let place = match (command, second) {
            // Biome names no line when the layout of a file is wrong.
            ("lint:biome", "format") => text.split(' ').next().map(|path| (path, 1)),
            // This prints a diff for each file with a wrong layout: diff a.go.orig a.go.
            ("lint:golangci-format", _) => text
                .strip_prefix("diff ")
                .and_then(|paths| Some((paths.split_once(' ')?.1, 1))),
            // mise also prints each command before it runs, after a $.
            _ => text.split(' ').find_map(place).filter(|_| !text.starts_with("$ ")),
        };
        let Some((path, line)) = place else {
            continue;
        };
        let type_checker = match path.rsplit('.').next() {
            Some("py") => "ty",
            Some("rs") => "cargo",
            _ => "tsc",
        };
        let tool = command.strip_prefix("lint:").unwrap_or(type_checker);
        let code = match tool {
            "ast-grep" => custom_rule,
            "clippy" => lint,
            // The linter's name comes last, in brackets.
            "golangci-lint" => text.rsplit('(').next().unwrap_or_default().trim_end_matches(')'),
            _ => second,
        };
        findings.push(Finding {
            tool: tool.to_owned(),
            path: path.to_owned(),
            line,
            code: code.to_owned(),
        });
    }
    findings
}

/// The path and the line in a word such as src/file.py:3:1, or src/file.ts(3,1) as tsc writes it.
fn place(word: &str) -> Option<(&str, usize)> {
    let mut parts = word.split([':', '(', ',']);
    let path = parts.next()?;
    let line = parts.next()?.parse().ok()?;
    let extension = Path::new(path).extension()?.to_str()?;
    // Biome's own config is the only jsonc file, and the style guide holds the only md files.
    let is_checked = ["py", "pyi", "ts", "tsx", "jsonc", "go", "rs", "md"].contains(&extension);
    is_checked.then_some((path, line))
}

/// Whether a finding comes from this part of a rule.
fn reports(rule: &Rule, part: &Enforcement, finding: &Finding) -> bool {
    let code = finding.code.as_str();
    let is_in = |names: &[String]| {
        let name = code.strip_prefix("lint/");
        name.map(|name| names.iter().any(|known| known == name))
    };
    let is_own = match part {
        Enforcement::AstGrep { language, .. } => {
            let mut ids = rule.ast_grep_ids(*language).into_iter();
            ids.any(|(id, _)| id == code)
        }
        Enforcement::Biome { rules, .. } => is_in(rules) == Some(true),
        Enforcement::BiomeFormat => ["format", "assist/source/organizeImports"].contains(&code),
        Enforcement::BiomeRecommended { except } => is_in(except) == Some(false),
        Enforcement::Clippy { deny, forbid, .. } => deny.iter().chain(forbid).any(|lint| lint == code),
        Enforcement::GolangciLint { linters, .. } => linters.iter().any(|linter| linter == code),
        Enforcement::Ruff { codes } => codes.iter().any(|known| rules::covers(known, code)),
        // Each part with this tool has its own command.
        Enforcement::GitGrep { language, .. } => {
            return finding.tool == format!("git-grep-{}", rule.part_name(*language));
        }
        _ => true,
    };
    is_own && finding.tool == part.tool()
}

/// The linters and formatters that a part names. Each one needs a bad example of its own.
fn go_tools(part: &Enforcement) -> &[String] {
    match part {
        Enforcement::GolangciFormat { formatters, .. } => formatters,
        Enforcement::GolangciLint { linters, .. } => linters,
        _ => &[],
    }
}

/// The files and codes that Biome reports when each file breaks the layout, a recommended rule and noExplicitAny.
fn biome_findings(config: &str, paths: &[&str]) -> BTreeSet<(String, String)> {
    let repo = Repo::new(&[("stan.toml", config)]);
    for path in paths {
        let code = "// A sample.\n\nexport function run(value: any): unknown {\n  debugger\n  return [value,  1]\n}\n";
        repo.write(path, code);
    }
    apply(&repo);
    let findings = run(&repo, &["run", "--output", "prefix", "lint:biome"]);
    findings
        .into_iter()
        .map(|finding| (finding.path, finding.code))
        .collect()
}

/// The files that `mise run typecheck` prints because the type checker skips them. It has to fail when there are any.
#[track_caller]
fn skipped_files(repo: &Repo) -> Vec<String> {
    let run = mise(repo, &["run", "typecheck"]);
    let output = run.out + &run.err;
    let files = output.lines().filter(|line| repo.has(line) && !line.is_empty());
    let files: Vec<String> = files.map(str::to_owned).collect();
    assert_eq!(run.code == Some(0), files.is_empty(), "{output}");
    files
}

/// Install the tools of every language and feature. When several tests did this at once, mise could run a command before
/// its tool was there.
fn install_tools() {
    let features = "features = [\"hooks\", \"ci\", \"secrets\"]\n";
    let languages = config(&SETUPS.map(|setup| setup.language));
    let repo = Repo::new(&[("stan.toml", &(features.to_owned() + &languages))]);
    apply(&repo);
    // Lint calls stan, and that has to be the one to test. A release with this version may not even exist yet.
    // mise only keeps a link to its folder, so that has to outlive this repo.
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join("stan");
    fs::create_dir_all(&folder).unwrap();
    let link = folder.join("stan");
    if link.is_symlink() {
        fs::remove_file(&link).unwrap();
    }
    symlink(env!("CARGO_BIN_EXE_stan"), &link).unwrap();
    let stan = format!("github:joesitton/stan@{VERSION}");
    for arguments in [&["link", "--force", &stan, folder.to_str().unwrap()][..], &["install"]] {
        let mut mise = Command::new("mise");
        mise.args(arguments);
        let done = finish(&mut repo.with_shared_tools(mise));
        assert_eq!(done.code, Some(0), "{arguments:?}: {}", done.err);
    }
}
