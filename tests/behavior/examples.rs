//! The built-in rules, proven on code: the real tools run with the settings stan generates.

use std::collections::BTreeSet;
use std::fs;
use std::path::Path;
use std::sync::OnceLock;

use stan::config::Language;
use stan::rules::{self, Enforcement, Example, Rule};

use crate::snippets::SNIPPETS;
use crate::support::{Repo, Run};

/// The tables of every language. A repo only uses those that `languages` names.
const TABLES: &str = r#"
[python]
version = "3.14"
source = ["src", "tests"]

[typescript]
runner = "bun"
"#;

const SETUPS: [Setup; 2] = [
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
            // Some rules leave tests alone, so no tool should report this file.
            (
                "tests/test_order.py",
                r#""""Tests may assert, and need no return types."""


def test_order():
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
        ],
        install: &["exec", "--", "bun", "install"],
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
    /// Ruff's code, Biome's category or the custom rule's id. It means nothing for the other tools, which check one
    /// thing each.
    code: String,
}

impl Setup {
    /// The parts of a rule that check this language.
    fn parts<'r>(&self, rule: &'r Rule) -> impl Iterator<Item = &'r Enforcement> {
        // A part doesn't name its language when the rule's folder already does.
        let is_own = rule.is_shared() || rule.folder() == self.language.name();
        let is_about = |part: &&Enforcement| part.language().is_none_or(|language| language == self.language);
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
        for rule in rules.iter().filter(|rule| self.parts(rule).next().is_some()) {
            for (name, example) in ["bad", "good"].iter().flat_map(|kind| self.examples(rule, kind)) {
                repo.write(&format!("{folder}/{name}.{}", self.extension), &example.code);
            }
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

        for rule in &rules {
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

/// The tests above only look at the languages they know, so an example in any other one would prove nothing.
#[test]
fn every_example_is_in_a_language_that_is_tested() {
    let known = SETUPS.map(|setup| setup.language.name());
    for rule in rules::load().unwrap() {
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
            // ty and tsc are told which folders to check.
            let parts = setup.parts(rule);
            let parts = parts.filter(|part| !matches!(part, Enforcement::Ty | Enforcement::Tsc { .. }));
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
    let [_, setup] = &SETUPS;
    let repo = Repo::new(setup.files);
    let config = format!("exclude = [\"src/gen/**\"]\n{}", config(&[Language::Typescript]));
    repo.write("stan.toml", &config);
    let paths = ["src/a.ts", "src/größe b.ts", "src/gen/c.ts"];
    for path in paths {
        repo.write(path, "// A sample.\n\nexport const a = 1\n");
    }
    let app = r#"{ "compilerOptions": { "composite": true }, "include": ["../src"] }"#;
    repo.write("app/tsconfig.json", app);
    apply(&repo);
    let installed = mise(&repo, setup.install);
    assert_eq!(installed.code, Some(0), "{}", installed.err);

    let own = &paths[..2];
    // What a base config says, what tsconfig.json adds to it, and the files that tsc then skips.
    let cases = [
        ("", r#""include": ["src"]"#, &[][..]),
        ("", r#""files": ["src/a.ts", "src/größe b.ts"]"#, &[]),
        (r#""include": ["src"]"#, r#""files": []"#, &[]),
        ("", r#""files": []"#, own),
        ("", r#""files": [], "references": [{ "path": "./app" }]"#, own),
        (r#""files": []"#, r#""exclude": []"#, own),
        ("", r#""include": ["src"], "exclude": ["src/a.ts"]"#, &own[..1]),
    ];
    for (base, files, skipped) in cases {
        repo.write("base.json", &format!("{{ {base} }}"));
        let extends = r#""extends": ["./base.json", "./tsconfig.stan.json"]"#;
        let options = r#""compilerOptions": { "noEmit": true, "types": [] }"#;
        repo.write("tsconfig.json", &format!("{{ {extends}, {options}, {files} }}"));
        let run = mise(&repo, &["run", "typecheck"]);
        let output = run.out + &run.err;
        let reported: Vec<&str> = paths.into_iter().filter(|path| output.contains(path)).collect();
        assert_eq!(reported, skipped, "{base} {files}: {output}");
        assert_eq!(run.code == Some(0), skipped.is_empty(), "{base} {files}: {output}");
    }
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

fn config(languages: &[Language]) -> String {
    let names: Vec<&str> = languages.iter().map(|language| language.name()).collect();
    format!("version = \"0.1.0\"\npreset = \"base\"\nlanguages = {names:?}\n{TABLES}")
}

fn apply(repo: &Repo) {
    let applied = repo.stan(&["apply", "--yes"]);
    assert_eq!(applied.code, Some(0), "{}", applied.err);
}

/// Run mise with the real tools.
fn mise(repo: &Repo, arguments: &[&str]) -> Run {
    INSTALLED.get_or_init(install_tools);
    repo.mise_with_shared_tools(arguments)
}

/// Install the tools of every language. When several tests did this at once, mise could run a command before its tool
/// was there.
fn install_tools() {
    let repo = Repo::new(&[("stan.toml", &config(&SETUPS.map(|setup| setup.language)))]);
    apply(&repo);
    let installed = repo.mise_with_shared_tools(&["install"]);
    assert_eq!(installed.code, Some(0), "{}", installed.err);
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
    for line in output.lines() {
        let Some((command, text)) = line.strip_prefix('[').and_then(|line| line.split_once("] ")) else {
            continue;
        };
        // ast-grep prints the rule's id on a line above the place.
        if let Some(rest) = text.strip_prefix("error[") {
            custom_rule = rest.split(']').next().unwrap_or_default();
        }
        let second = text.split(' ').nth(1).unwrap_or_default();
        let place = match (command, second) {
            // Biome names no line when the layout of a file is wrong.
            ("lint:biome", "format") => text.split(' ').next().map(|path| (path, 1)),
            // mise also prints each command before it runs, after a $.
            _ => text.split(' ').find_map(place).filter(|_| !text.starts_with("$ ")),
        };
        let Some((path, line)) = place else {
            continue;
        };
        let type_checker = if path.ends_with(".py") { "ty" } else { "tsc" };
        let tool = command.strip_prefix("lint:").unwrap_or(type_checker);
        let code = if tool == "ast-grep" { custom_rule } else { second };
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
    // Biome's own config is the only jsonc file.
    let is_checked = ["py", "pyi", "ts", "tsx", "jsonc"].contains(&extension);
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
        Enforcement::Ruff { codes } => codes.iter().any(|known| rules::covers(known, code)),
        // Each part with this tool has its own command.
        Enforcement::GitGrep { language, .. } => {
            return finding.tool == format!("git-grep-{}", rule.part_name(*language));
        }
        _ => true,
    };
    is_own && finding.tool == part.tool()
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
