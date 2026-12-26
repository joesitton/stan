//! `.stan/`: the rules that a repo adds itself, and `stan test`, which checks them.

use std::process::Command;

use serde_json::{Value, json};
use stan::config::Language;

use crate::examples::{apply, config, mise, with_tools};
use crate::support::{Repo, Run, finish};

const NO_PRINT: &str = r#"+++
title = "Log instead of printing"
tier = "core"
applies = ["**/*.py"]

[[enforce]]
tool = "ast-grep"
rule = { pattern = "print($$$ARGS)" }
fix = "Use the logger."
+++

Nobody reads what a service prints.

## Bad

```python
print("hello")
```

## Good

```python
log.info("hello")
```
"#;

/// Both the text search and the reviewer look at Markdown, which the pages with bad examples are too.
const NO_SOON: &str = r#"+++
title = "Say when"
tier = "guideline"
applies = ["**/*.md"]

[[enforce]]
tool = "git-grep"
regex = ' soon'
fix = "Name a date."

[[enforce]]
tool = "reviewer"
question = "Does every plan have a date?"
+++

Soon means something else to everyone.

## Bad

```markdown
It ships soon.
```

## Good

```markdown
It ships on Friday.
```
"#;

const PRINT: &str = ".stan/python/no-print.md";
const SOON: &str = ".stan/shared/no-soon.md";
const PRINTS: &str = "\"\"\"Say hello.\"\"\"\n\nprint(\"hello\")\n";

#[test]
fn a_rule_of_the_repos_own_works_like_a_built_in_one() {
    let exception = "\n[[exception]]\nrule = \"python/no-print\"\npaths = [\"scripts/**\"]\nreason = \"For people.\"\n";
    let repo = with_rules(exception, &[(PRINT, NO_PRINT), (SOON, NO_SOON)]);
    repo.write("scripts/hello.py", PRINTS);
    apply(&repo);
    assert_eq!(repo.stan(&["check"]).out, "ok  This repo matches stan.toml.\n");
    let clean = mise(&repo, &["run", "lint"]);
    assert_eq!(clean.code, Some(0), "{}{}", clean.out, clean.err);

    repo.write("src/hello.py", PRINTS);
    repo.write("plan.md", "It ships soon.\n");
    let found = mise(&repo, &["run", "lint"]);
    let shown = found.out + &found.err;
    assert_ne!(found.code, Some(0));
    for expected in [
        "error[no-print]",
        "src/hello.py:3:1",
        "plan.md:1:It ships soon.",
        "Name a date.",
    ] {
        assert!(shown.contains(expected), "{expected}: {shown}");
    }
    for unexpected in ["scripts/hello.py", "docs/style/shared.md:", ".stan/shared/no-soon.md:"] {
        assert!(!shown.contains(unexpected), "{unexpected}: {shown}");
    }

    assert!(repo.read("docs/style/python.md").contains("\n## no-print\n"));
    let explained = repo.stan(&["explain", "no-print"]);
    assert!(
        explained.out.contains("Nobody reads what a service prints."),
        "{}",
        explained.err
    );
}

#[test]
fn a_reviewer_judges_the_rules_of_the_repo_too() {
    let repo = with_rules("", &[(SOON, NO_SOON)]);
    apply(&repo);
    repo.track();
    let identity = ["-c", "user.name=Test", "-c", "user.email=test@example.com"];
    git(
        &repo,
        &[&identity[..], &["commit", "--quiet", "--message", "feat: start"]].concat(),
    );
    repo.write("plan.md", "It ships on Friday.\n");
    let run = repo.stan(&["review", "--base", "HEAD"]);
    let review = "shared/no-soon\n  Does every plan have a date?\n  plan.md\n";
    assert!(run.out.contains(review), "{}{}", run.out, run.err);
}

/// A rule that nothing checks would look as if the code keeps it.
#[test]
fn a_file_that_cannot_be_a_rule_is_refused() {
    let not_a_rule = "not a rule; a rule is a file such as";
    let go = NO_PRINT.replace("**/*.py", "**/*.go");
    let ruff = NO_PRINT.replace(
        "tool = \"ast-grep\"\nrule = { pattern = \"print($$$ARGS)\" }\nfix = \"Use the logger.\"",
        "tool = \"ruff\"\ncodes = [\"T201\"]",
    );
    let twice = NO_PRINT.replace(
        "+++\n\nNobody",
        "\n[[enforce]]\ntool = \"ast-grep\"\nrule = { pattern = \"pprint($A)\" }\nfix = \"No.\"\n+++\n\nNobody",
    );
    let for_go = NO_PRINT.replace("tool = \"ast-grep\"", "tool = \"ast-grep\"\nlanguage = \"go\"");
    let only_go = for_go.replace("**/*.py", "**/*.go");
    let go_twice = only_go.replace(
        "+++\n\nNobody",
        "\n[[enforce]]\ntool = \"git-grep\"\nlanguage = \"go\"\nregex = \"print\"\nfix = \"No.\"\n+++\n\nNobody",
    );
    let braces = NO_PRINT.replace("**/*.py", "**/*.{py,pyi}");
    let cases = [
        (".stan/ast-grep/python/no-print.md", NO_PRINT, not_a_rule),
        (
            PRINT,
            &braces,
            "applies has '**/*.{py,pyi}'; name one glob for each ending",
        ),
        (
            ".stan/shared/no-print.md",
            &only_go,
            "stan.toml doesn't have go in languages",
        ),
        (
            ".stan/shared/no-print.md",
            &go_twice,
            "stan.toml doesn't have go in languages",
        ),
        (
            ".stan/python/suppression-reason-python.md",
            NO_PRINT,
            "shared/suppression-reason already uses the name suppression-reason-python",
        ),
        (
            ".stan/github/no-print.md",
            NO_PRINT,
            "a rule in .stan/github can't use ast-grep, only git-grep and reviewer",
        ),
        (".stan/notes.txt", NO_PRINT, not_a_rule),
        (".stan/pyton/no-print.md", NO_PRINT, not_a_rule),
        (".stan/python/no-print.txt", NO_PRINT, not_a_rule),
        (".stan/python/no print.md", NO_PRINT, not_a_rule),
        (PRINT, "Don't print.\n", "must start with a header"),
        (
            ".stan/python/pathlib.md",
            NO_PRINT,
            "python/pathlib already uses the name pathlib",
        ),
        (".stan/go/no-print.md", &go, "stan.toml doesn't have go in languages"),
        (
            ".stan/github/no-soon.md",
            NO_SOON,
            "stan.toml doesn't have ci in features",
        ),
        (".stan/shared/no-print.md", NO_PRINT, "ast-grep needs a language here"),
        (".stan/shared/no-print.md", &for_go, "applies has no glob for Go files"),
        (PRINT, &for_go, "only a rule in shared names a language"),
        (PRINT, &ruff, "can't use ruff, only ast-grep, git-grep and reviewer"),
        (PRINT, &twice, "has two ast-grep tables for the same files"),
    ];
    for (path, text, problem) in cases {
        let run = with_rules("", &[(path, text)]).stan(&["check"]);
        assert!(run.err.starts_with(&format!("stan: {path}: ")), "{path}: {}", run.err);
        assert!(run.err.contains(problem), "{path}: {}", run.err);
        assert_eq!(run.code, Some(2), "{path}");
    }
}

#[test]
fn the_examples_show_whether_a_rule_works() {
    let good = with_rules("", &[(PRINT, NO_PRINT), (SOON, NO_SOON)]);
    let run = test(&good, &[]);
    assert_eq!(run.out, "ok  The examples of 2 rules hold.\n", "{}", run.err);
    assert_eq!(run.code, Some(0));
    assert_eq!(
        test(&with_rules("", &[]), &[]).out,
        "ok  This repo has no rules of its own.\n"
    );

    let bad = "print(\"hello\")";
    let cases = [
        (PRINT, NO_PRINT.replace(bad, "write()"), "nothing reports bad example 1"),
        (
            PRINT,
            NO_PRINT.replace("log.info(", "print("),
            "ast-grep reports good example 1",
        ),
        (
            SOON,
            NO_SOON.replace("on Friday", "soon"),
            "git-grep reports good example 1",
        ),
        (
            SOON,
            NO_SOON.replace("ships soon", "ships"),
            "git-grep reports no bad example",
        ),
        (
            PRINT,
            NO_PRINT.replace("```python\nlog", "```text\nlog"),
            "nothing in the rule checks good example 1, which is in 'text'",
        ),
    ];
    for (path, text, message) in cases {
        let run = test(&with_rules("", &[(path, &text)]), &["--json"]);
        let result: Value = serde_json::from_str(&run.out).unwrap_or_else(|_| panic!("{message}: {}", run.err));
        assert_eq!(result, json!({ "problems": [{ "path": path, "message": message }] }));
        assert_eq!(run.code, Some(1));
    }

    // A pattern that the tool itself refuses isn't a finding.
    for (path, text, tool) in [
        (PRINT, NO_PRINT.replace("pattern =", "kind ="), "ast-grep failed: "),
        (SOON, NO_SOON.replace("' soon'", "'('"), "git grep failed: "),
    ] {
        let run = test(&with_rules("", &[(path, &text)]), &[]);
        assert!(run.err.contains(tool), "{}{}", run.out, run.err);
        assert_eq!(run.code, Some(2));
    }
}

/// mise would read {{ and {% in a command as a template of its own.
#[test]
fn a_text_rule_can_name_what_mise_treats_as_special() {
    let rule = NO_SOON
        .replace("regex = ' soon'", r"regex = '[{][{] *github|\{%'")
        .replace("Name a date.", "Put ${{ github.ref }} in env, not {% x %} or {# y #}.")
        .replace("ships soon", "ships ${{ github.ref }}");
    let repo = with_rules("", &[(".stan/shared/no-refs.md", &rule)]);
    repo.write("plan.md", "It ships {{ github.ref }}.\n");
    assert_eq!(test(&repo, &[]).out, "ok  The examples of 1 rule hold.\n");
    let run = mise(&repo, &["run", "--output", "prefix", "lint:git-grep-no-refs"]);
    let shown = run.out + &run.err;
    for expected in [
        "plan.md:1:It ships {{ github.ref }}.",
        "] Put ${{ github.ref }} in env, not {% x %} or {# y #}.",
    ] {
        assert!(shown.contains(expected), "{expected}: {shown}");
    }
}

/// Its examples must not end up where stan puts the rule files.
#[test]
fn a_rule_can_be_called_rules() {
    let repo = with_rules("", &[(".stan/python/rules.md", NO_PRINT)]);
    let run = test(&repo, &[]);
    assert_eq!(run.out, "ok  The examples of 1 rule hold.\n", "{}", run.err);
}

/// Only the grammar for TSX knows this kind of code, and the other one refuses the whole rule.
#[test]
fn a_rule_about_jsx_only_uses_the_grammar_for_it() {
    let rule = NO_PRINT
        .replace("**/*.py", "**/*.tsx")
        .replace("pattern = \"print($$$ARGS)\"", "kind = \"jsx_element\"")
        .replace("```python", "```tsx")
        .replace("print(\"hello\")", "const a = <b>hello</b>");
    let repo = Repo::new(&[("stan.toml", &config(&[Language::Typescript]))]);
    repo.write(".stan/typescript/no-jsx.md", &rule);
    repo.write("src/a.tsx", "const a = <b>hello</b>\n");
    let run = test(&repo, &[]);
    assert_eq!(run.out, "ok  The examples of 1 rule hold.\n", "{}", run.err);
    let run = mise(&repo, &["run", "--output", "prefix", "lint:ast-grep"]);
    let shown = run.out + &run.err;
    for expected in ["error[no-jsx]", "src/a.tsx:1:11"] {
        assert!(shown.contains(expected), "{shown}");
    }

    // A folder can hold both kinds of files, so the other grammar gets the rule too.
    repo.write(".stan/typescript/no-jsx.md", &rule.replace("**/*.tsx", "src/**"));
    let run = test(&repo, &[]);
    let hint = "A rule about JSX needs globs that end in .tsx, such as **/*.tsx";
    assert!(run.err.contains(hint), "{}{}", run.out, run.err);
    assert_eq!(run.code, Some(2));
}

/// TSX is a grammar of its own for ast-grep.
#[test]
fn a_typescript_rule_also_covers_tsx() {
    let rule = NO_PRINT
        .replace("**/*.py", "**/*.ts\", \"**/*.tsx")
        .replace("```python", "```typescript");
    let repo = Repo::new(&[("stan.toml", &config(&[Language::Typescript]))]);
    repo.write(".stan/typescript/no-print.md", &rule);
    for name in ["src/a.ts", "src/b.tsx"] {
        repo.write(name, "print(1)\n");
    }
    apply(&repo);
    let run = mise(&repo, &["run", "--output", "prefix", "lint:ast-grep"]);
    let shown = run.out + &run.err;
    for expected in ["src/a.ts:1:1", "src/b.tsx:1:1"] {
        assert!(shown.contains(expected), "{shown}");
    }
    assert_eq!(test(&repo, &[]).out, "ok  The examples of 1 rule hold.\n");
}

/// A Python repo. `more` goes at the end of its stan.toml.
fn with_rules(more: &str, rules: &[(&str, &str)]) -> Repo {
    let repo = Repo::new(&[("stan.toml", &(config(&[Language::Python]) + more))]);
    for (path, text) in rules {
        repo.write(path, text);
    }
    repo
}

fn git(repo: &Repo, arguments: &[&str]) {
    let done = Command::new("git").args(arguments).current_dir(repo.root()).status();
    assert!(done.expect("git starts").success());
}

/// Run stan test with the tools that mise has for the repo.
fn test(repo: &Repo, arguments: &[&str]) -> Run {
    apply(repo);
    let mut stan = Command::new("mise");
    stan.args(["exec", "--", env!("CARGO_BIN_EXE_stan"), "test"])
        .args(arguments);
    finish(&mut with_tools(repo, stan))
}
