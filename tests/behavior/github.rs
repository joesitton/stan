//! The rules for GitHub workflows, proven on their examples, and `stan check --github`.

use std::collections::BTreeSet;
use std::env;
use std::fs::{self, Permissions};
use std::os::unix::fs::PermissionsExt;

use serde_json::{Value, json};
use stan::rules::{self, Enforcement, Rule};

use crate::examples::{apply, config, mise};
use crate::releases::releasing;
use crate::support::{Repo, Run, finish};

/// What GitHub answers about a repo that is set up as stan expects.
const GOOD: &str = r#"{
  "html_url": "https://github.com/example/notes",
  "allow_squash_merge": true,
  "allow_merge_commit": false,
  "allow_rebase_merge": false,
  "squash_merge_commit_title": "PR_TITLE"
}"#;

/// A gh that knows two questions. It prints a saved answer, and ends with a code. Without an answer to the second one, it
/// refuses, as GitHub does for someone who isn't an admin.
const GH: &str = r#"#!/bin/sh
case "$*" in
  'api repos/{owner}/{repo}') cat answer.json ;;
  'api repos/{owner}/{repo}/actions/permissions/workflow')
    test -f actions.json || { echo 'no permission' >&2; exit 1; }
    cat actions.json
    ;;
  *) exit 9 ;;
esac
code=CODE
test $code = 0 || echo 'no luck' >&2
exit $code
"#;

/// A workflow with one mistake for zizmor and one for actionlint.
const WRONG: &str = "name: Notes
on: push
permissions: {}
jobs:
  notes:
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@v7
        with:
          persist-credentials: false
      - run: echo ${{ matrix.os }}
";

#[test]
fn every_workflow_rule_reports_its_bad_examples_and_no_tool_reports_a_good_one() {
    let rules = rules::load().unwrap();
    let repo = with_ci("");
    let own: Vec<_> = rules.iter().filter(|rule| rule.folder() == "github").collect();
    for rule in &own {
        for (kind, examples) in [("bad", &rule.bad), ("good", &rule.good)] {
            for (index, example) in examples.iter().enumerate() {
                let path = format!(".github/workflows/{}_{kind}_{index}.yml", rule.name());
                repo.write(&path, &example.code);
            }
        }
    }
    let run = mise(&repo, &["run", "lint"]);
    let output = run.out + &run.err;
    let findings = findings_in(&output);

    let mut mistakes = Vec::new();
    // No tool can report what a reviewer judges.
    let is_judged = |rule: &&&Rule| matches!(rule.enforce[..], [Enforcement::Reviewer { .. }]);
    for rule in own.iter().filter(|rule| !is_judged(rule)) {
        let is_reported = |part: &Enforcement, file: &str| {
            let is_own = |name: &String| match part {
                Enforcement::Zizmor { audits } => audits.contains(name),
                part => part.tool() == name,
            };
            let mut there = findings.iter().filter(|(path, _)| path.contains(file));
            there.any(|(_, name)| is_own(name))
        };
        for index in 0..rule.bad.len() {
            let file = format!("{}_bad_{index}", rule.name());
            if !rule.enforce.iter().any(|part| is_reported(part, &file)) {
                mistakes.push(format!("{file}: not reported by its own rule"));
            }
        }
        for part in &rule.enforce {
            if !is_reported(part, &format!("{}_bad_", rule.name())) {
                mistakes.push(format!("{}: {} reports no bad example", rule.id, part.tool()));
            }
        }
    }
    // This includes the files that stan generates.
    for (path, name) in findings.iter().filter(|(path, _)| !path.contains("_bad_")) {
        mistakes.push(format!("{path}: reported by {name}"));
    }
    assert!(mistakes.is_empty(), "{}\n{output}", mistakes.join("\n"));
}

#[test]
fn a_workflow_rule_that_is_off_is_not_reported() {
    let repo = with_ci("\n[[exception]]\nrule = \"github/pinned-actions\"\nreason = \"A prototype.\"\n");
    let valid = WRONG.replace("${{ matrix.os }}", "notes");
    repo.write(".github/workflows/notes.yml", &valid);
    let run = mise(&repo, &["run", "lint"]);
    assert_eq!(run.code, Some(0), "{}{}", run.out, run.err);
}

/// Both tools would choose other files by themselves than the rest of lint does.
#[test]
fn workflow_checks_follow_the_excludes() {
    let config = config(&[]);
    let settings = "features = [\"ci\"]\nexclude = [\"third_party/**\", \".github/workflows/generated.yml\"]\n";
    let repo = Repo::new(&[("stan.toml", &(settings.to_owned() + &config))]);
    apply(&repo);
    let action = "name: Notes\ndescription: Notes\nruns:\n  using: composite\n  steps:\n    - uses: example/notes@v7\n";
    for (path, text) in [
        ("third_party/notes/action.yml", action),
        (".github/workflows/generated.yml", WRONG),
        ("own/action.yml", action),
        (".github/workflows/notes.yml", WRONG),
    ] {
        repo.write(path, text);
    }

    let run = mise(&repo, &["run", "lint"]);
    let output = run.out + &run.err;
    let findings: BTreeSet<_> = findings_in(&output).into_iter().collect();
    let expected = [
        (".github/workflows/notes", "actionlint"),
        (".github/workflows/notes", "unpinned-uses"),
        ("own/action", "unpinned-uses"),
    ];
    let expected = expected.map(|(path, name)| (path.to_owned(), name.to_owned()));
    assert_eq!(findings, BTreeSet::from(expected), "{output}");
}

/// Dependabot is told to skip stan's own workflows. Its run fails when that leaves nothing to look at.
#[test]
fn dependabot_is_set_up_only_for_the_repos_own_actions() {
    let repo = with_ci("");
    let settings = ".github/dependabot.yml";
    let is_clean = |repo: &Repo| repo.stan(&["check"]).code == Some(0);
    assert!(!repo.has(settings) && is_clean(&repo));

    let workflow = "name: Notes\non: push\npermissions: {}\njobs:\n  notes:\n    runs-on: ubuntu-latest\n    timeout-minutes: 5\n    steps:\n      - run: echo hello\n";
    for path in [
        ".github/workflows/notes.yml",
        ".github/workflows/notes.yaml",
        "action.yml",
        "action.yaml",
    ] {
        repo.write(path, workflow);
        assert!(!is_clean(&repo), "{path}");
        apply(&repo);
        assert!(repo.has(settings) && is_clean(&repo), "{path}");
        if path.starts_with(".github") {
            let lint = mise(&repo, &["run", "lint:zizmor"]);
            assert_eq!(lint.code, Some(0), "{path}: {}{}", lint.out, lint.err);
        }
        repo.remove(path);
        apply(&repo);
        assert!(!repo.has(settings), "{path}");
    }

    // Dependabot doesn't look for these.
    for path in [".github/workflows/stan-notes.yml", "own/action.yml"] {
        repo.write(path, workflow);
        apply(&repo);
        assert!(!repo.has(settings), "{path}");
    }
}

/// A config of the repo's own could otherwise turn off every rule.
#[test]
fn a_config_of_the_repos_own_does_not_loosen_the_workflow_rules() {
    let repo = with_ci("");
    repo.write(".github/workflows/notes.yml", WRONG);
    let zizmor = "rules:\n  unpinned-uses:\n    disable: true\n";
    repo.write(".github/zizmor.yml", zizmor);
    let actionlint = "paths:\n  .github/workflows/**/*.yml:\n    ignore:\n      - .*\n";
    repo.write(".github/actionlint.yaml", actionlint);
    let run = mise(&repo, &["run", "lint"]);
    let output = run.out + &run.err;
    for reported in ["unpinned-uses", "property \"os\" is not defined"] {
        assert!(output.contains(reported), "{output}");
    }
}

#[test]
fn github_settings_that_match_are_clean() {
    let run = check(GOOD, 0);
    assert_eq!(run.err, "");
    assert_eq!(problems(&run), json!([]));
    assert_eq!(run.code, Some(0));
}

#[test]
fn each_wrong_github_setting_is_reported() {
    let title = "Set the default commit message for squash merging to one that starts with the pull request title";
    let cases = [
        (
            ["\"allow_squash_merge\": true", "\"allow_squash_merge\": false"],
            ["Pull requests can't be squashed", "Turn on 'Allow squash merging'"],
        ),
        (
            ["\"allow_merge_commit\": false", "\"allow_merge_commit\": true"],
            [
                "Merge commits skip the check of the title",
                "Turn off 'Allow merge commits'",
            ],
        ),
        (
            ["\"allow_rebase_merge\": false", "\"allow_rebase_merge\": true"],
            [
                "Rebase merges skip the check of the title",
                "Turn off 'Allow rebase merging'",
            ],
        ),
        (
            ["\"PR_TITLE\"", "\"COMMIT_OR_PR_TITLE\""],
            [
                "A squashed commit doesn't always get the title of its pull request",
                title,
            ],
        ),
    ];
    for ([from, to], [message, fix]) in cases {
        let run = check(&GOOD.replace(from, to), 0);
        let expected = json!([{
            "kind": "github-setting",
            "path": "https://github.com/example/notes/settings",
            "message": message,
            "fix": fix,
        }]);
        assert_eq!(problems(&run), expected, "{to}");
        assert_eq!(run.code, Some(1), "{to}");
    }
}

/// Release Please keeps a pull request open, and only a repo with releases needs that.
#[test]
fn a_repo_with_releases_lets_actions_open_pull_requests() {
    let forbidden = json!([{
        "kind": "github-setting",
        "path": "https://github.com/example/notes/settings/actions",
        "message": "GitHub Actions can't open the pull request for a release",
        "fix": "Turn on 'Allow GitHub Actions to create and approve pull requests'",
    }]);
    for (is_allowed, expected) in [(true, json!([])), (false, forbidden)] {
        let repo = releasing("0.1.0");
        let answer = json!({ "can_approve_pull_request_reviews": is_allowed });
        repo.write("actions.json", &answer.to_string());
        let run = check_in(&repo, GOOD, 0);
        assert_eq!(run.err, "");
        assert_eq!(problems(&run), expected);
    }
}

/// GitHub leaves the settings out for someone who can't change them.
#[test]
fn settings_that_github_does_not_show_stop_the_check() {
    let run = check("{ \"html_url\": \"https://github.com/example/notes\" }", 0);
    let who = "people who can write to https://github.com/example/notes";
    let message = format!("stan: GitHub only shows the merge settings to {who}\n");
    assert_eq!(run.err, message);
    assert_eq!(run.out, "");
    assert_eq!(run.code, Some(2));

    let run = check("", 1);
    assert_eq!(run.err, "stan: gh failed: no luck\n");
    assert_eq!(run.code, Some(2));

    // Someone who can write sees the merge settings, but not what workflows may do.
    let run = check_in(&releasing("0.1.0"), GOOD, 0);
    let who = "admins of https://github.com/example/notes";
    let message = format!("stan: GitHub only shows the Actions settings to {who}: gh failed: no permission\n");
    assert_eq!(run.err, message);
    assert_eq!(run.out, "");
    assert_eq!(run.code, Some(2));
}

/// A repo without a language, but with GitHub workflows. `more` goes at the end of its stan.toml.
fn with_ci(more: &str) -> Repo {
    let features = "features = [\"ci\", \"dependencies\"]\n";
    let repo = Repo::new(&[("stan.toml", &format!("{features}{}{more}", config(&[])))]);
    apply(&repo);
    repo
}

/// The path and the rule or tool of every place that lint reports.
fn findings_in(output: &str) -> Vec<(String, String)> {
    let mut findings = Vec::new();
    let mut audit = "";
    for line in output.lines() {
        let line = line.strip_prefix("[lint:");
        let Some((command, text)) = line.and_then(|line| line.split_once("] ")) else {
            continue;
        };
        // zizmor prints the rule on a line above the place, such as error[unpinned-uses]: unpinned action reference.
        if let Some((level, rest)) = text.split_once('[')
            && ["error", "warning", "help", "info"].contains(&level)
        {
            audit = rest.split(']').next().unwrap_or_default();
        }
        let place = text.trim_start().trim_start_matches("--> ");
        let Some((path, _)) = place.trim_start_matches("./").split_once(".yml:") else {
            continue;
        };
        let name = match command {
            "zizmor" => audit,
            command if command.starts_with("git-grep-") => "git-grep",
            command => command,
        };
        findings.push((path.to_owned(), name.to_owned()));
    }
    findings
}

/// Run `stan check --github` in a repo without releases.
fn check(answer: &str, code: u8) -> Run {
    check_in(&Repo::new(&[("stan.toml", &config(&[]))]), answer, code)
}

/// Run `stan check --github` with a gh that ends with a code after its answer.
fn check_in(repo: &Repo, answer: &str, code: u8) -> Run {
    apply(repo);
    repo.write("answer.json", answer);
    repo.write("bin/gh", &GH.replace("CODE", &code.to_string()));
    let bin = repo.root().join("bin");
    fs::set_permissions(bin.join("gh"), Permissions::from_mode(0o755)).unwrap();
    let path = format!("{}:{}", bin.display(), env::var("PATH").unwrap());
    let mut stan = repo.command();
    stan.args(["check", "--github", "--json"]).env("PATH", path);
    finish(&mut stan)
}

fn problems(run: &Run) -> Value {
    let mut result: Value = serde_json::from_str(&run.out).expect("the output is JSON");
    result["problems"].take()
}
