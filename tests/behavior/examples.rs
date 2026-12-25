//! The built-in rules, proven on code: the real tools run with the settings stan generates.

use std::collections::BTreeSet;
use std::fs;
use std::path::Path;

use stan::rules::{self, Enforcement, Rule};

use crate::snippets::SNIPPETS;
use crate::support::Repo;

const CONFIG: &str = r#"version = "0.1.0"
preset = "base"
languages = ["python"]

[python]
version = "3.14"
source = ["src", "tests"]
"#;

const PROJECT: &str = r#"[project]
name = "examples"
version = "0.1.0"
requires-python = ">=3.14"
"#;

/// Some rules leave tests alone, so no tool should report this file.
const TESTS: &str = r#""""Tests may assert, and need no return types."""


def test_order():
    """The smaller number comes first."""
    assert sorted([2, 1]) == [1, 2]
"#;

/// A place that a tool reports.
struct Finding {
    tool: String,
    path: String,
    line: usize,
    /// Ruff's code or the custom rule's id. It means nothing for the other tools, which check one thing each.
    code: String,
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
    let repo = with_examples(&rules, "src");
    let locked = repo.mise_with_tools(&["exec", "--", "uv", "lock"]);
    assert_eq!(locked.code, Some(0), "{}", locked.err);
    let mut findings = run(&repo, &["run", "lint"]);
    findings.extend(run(&repo, &["run", "--output", "prefix", "typecheck"]));

    let mut mistakes = Vec::new();
    for rule in &rules {
        let bad: Vec<String> = (0..rule.bad.len()).map(|index| file_name(rule, "bad", index)).collect();
        let is_reported = |enforcement: &Enforcement, file: &String| {
            let mut own = findings.iter().filter(|finding| finding.file() == file);
            own.any(|finding| reports(rule, enforcement, finding))
        };
        for file in &bad {
            if !rule.enforce.iter().any(|enforcement| is_reported(enforcement, file)) {
                mistakes.push(format!("{file}: not reported by its own rule"));
            }
        }
        for enforcement in &rule.enforce {
            if !bad.iter().any(|file| is_reported(enforcement, file)) {
                mistakes.push(format!("{}: {} reports no bad example", rule.id, enforcement.tool()));
            }
        }
    }
    for finding in findings.iter().filter(|finding| !finding.path.contains("_bad_")) {
        mistakes.push(format!(
            "{}: reported by {} ({})",
            finding.path, finding.tool, finding.code
        ));
    }
    assert!(mistakes.is_empty(), "{}", mistakes.join("\n"));
}

/// Some tools skip a folder that starts with a dot, unless they are told not to.
#[test]
fn every_lint_rule_also_checks_hidden_folders() {
    let rules = rules::load().unwrap();
    let findings = run(&with_examples(&rules, ".github/scripts"), &["run", "lint"]);
    let mut silent = Vec::new();
    for rule in &rules {
        // ty is told which folders to check.
        let parts = rule.enforce.iter().filter(|part| !matches!(part, Enforcement::Ty));
        let missing = parts.filter(|part| !findings.iter().any(|finding| reports(rule, part, finding)));
        silent.extend(missing.map(|part| format!("{}: {}", rule.id, part.tool())));
    }
    assert!(silent.is_empty(), "{}", silent.join("\n"));
}

/// git lists the files for complexipy. Without that list nothing is checked, which must not look like clean code.
#[test]
fn the_complexity_check_fails_when_git_cannot_list_the_files() {
    let repo = Repo::new(&[("stan.toml", CONFIG)]);
    apply(&repo);
    let without_files = repo.mise_with_tools(&["run", "lint:complexipy"]);
    assert_eq!(without_files.code, Some(0), "{}", without_files.err);

    fs::remove_dir_all(repo.root().join(".git")).unwrap();
    let without_git = repo.mise_with_tools(&["run", "lint:complexipy"]);
    assert!(without_git.err.contains("not a git repository"), "{}", without_git.err);
    assert_ne!(without_git.code, Some(0));
}

#[test]
fn every_custom_rule_reports_the_right_lines_of_its_snippets() {
    let repo = Repo::new(&[("stan.toml", CONFIG)]);
    for (path, _, code) in SNIPPETS {
        repo.write(path, code);
    }
    apply(&repo);
    let findings = run(&repo, &["run", "--output", "prefix", "lint:ast-grep"]);
    let mut mistakes = Vec::new();
    for (path, rule, code) in SNIPPETS {
        let lines: Vec<&str> = code.lines().collect();
        let own = findings
            .iter()
            .filter(|finding| finding.path == path && finding.code == rule);
        let reported: BTreeSet<usize> = own.map(|finding| finding.line).collect();
        for (index, line) in lines.iter().enumerate() {
            let is_wanted = index > 0 && lines[index - 1].trim() == "# reported";
            let number = index + 1;
            if is_wanted != reported.contains(&number) {
                let what = if is_wanted { "misses" } else { "reports" };
                mistakes.push(format!("{rule} {what} {path}:{number}: {}", line.trim()));
            }
        }
    }
    assert!(mistakes.is_empty(), "{}", mistakes.join("\n"));
}

/// A repo that stan has set up, with every example in its own file in a folder.
fn with_examples(rules: &[Rule], folder: &str) -> Repo {
    let repo = Repo::new(&[
        ("stan.toml", CONFIG),
        ("pyproject.toml", PROJECT),
        ("tests/test_order.py", TESTS),
    ]);
    for rule in rules {
        for (kind, examples) in [("bad", &rule.bad), ("good", &rule.good)] {
            for (index, example) in examples.iter().enumerate() {
                assert_eq!(example.language, "python", "{}", rule.id);
                let path = format!("{folder}/{}.py", file_name(rule, kind, index));
                repo.write(&path, &example.code);
            }
        }
    }
    apply(&repo);
    repo
}

fn file_name(rule: &Rule, kind: &str, index: usize) -> String {
    format!("{}_{kind}_{}", rule.id.replace(['/', '-'], "_"), index + 1)
}

fn apply(repo: &Repo) {
    let applied = repo.stan(&["apply", "--yes"]);
    assert_eq!(applied.code, Some(0), "{}", applied.err);
}

/// What the tools report when mise runs one of the repo's commands.
fn run(repo: &Repo, arguments: &[&str]) -> Vec<Finding> {
    let run = repo.mise_with_tools(arguments);
    // Only shown when the test fails.
    println!("{}{}", run.out, run.err);
    findings_in(&(run.out + &run.err))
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
        // mise also prints each command before it runs, after a $.
        let place = text.split(' ').find_map(place).filter(|_| !text.starts_with("$ "));
        let Some((path, line)) = place else {
            continue;
        };
        let tool = command.strip_prefix("lint:").unwrap_or("ty");
        let code = match tool {
            "ast-grep" => custom_rule,
            _ => text.split(' ').nth(1).unwrap_or_default(),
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

/// The path and the line in a word such as src/file.py:3:1.
fn place(word: &str) -> Option<(&str, usize)> {
    let mut parts = word.split(':');
    let path = parts.next()?;
    let line = parts.next()?.parse().ok()?;
    let is_python = path.ends_with(".py") || path.ends_with(".pyi");
    is_python.then_some((path, line))
}

/// Whether a finding comes from this part of a rule.
fn reports(rule: &Rule, enforcement: &Enforcement, finding: &Finding) -> bool {
    let is_own = match enforcement {
        Enforcement::AstGrep { language, .. } => finding.code == rule.ast_grep_id(*language),
        Enforcement::Ruff { codes } => codes.iter().any(|known| rules::covers(known, &finding.code)),
        // Each rule with this tool has its own command.
        Enforcement::GitGrep { .. } => return finding.tool == format!("git-grep-{}", rule.name()),
        _ => true,
    };
    is_own && finding.tool == enforcement.tool()
}
