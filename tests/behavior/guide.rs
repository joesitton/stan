//! What people and agents read: the pages in `docs/style/` and stan's section of `AGENTS.md`.

use stan::config::Language;
use stan::rules;

use crate::examples::{apply, config};
use crate::support::Repo;

const EVERYTHING: &str =
    "features = [\"hooks\", \"ci\", \"agents\", \"secrets\", \"dependencies\"]\naddons = [\"docs\", \"cli\"]\n";
const AGENTS: &str = "AGENTS.md";
const OWN: &str = "# Notes\n\nBe kind.\n";

/// Lint messages and `stan explain` point to these places.
#[test]
fn every_rule_has_its_place_in_the_guide() {
    let languages = [Language::Python, Language::Typescript, Language::Go];
    let repo = set_up(EVERYTHING, &languages);
    for rule in rules::load().unwrap() {
        let page = repo.read(&rule.guide());
        let heading = format!("\n## {}\n", rule.name());
        assert_eq!(page.matches(&heading).count(), 1, "{}", rule.id);
    }
}

#[test]
fn a_rule_is_shown_with_its_reason_and_examples() {
    let page = set_up("", &[Language::Python]).read("docs/style/python.md");
    assert!(page.starts_with("<!-- Managed by stan. Change stan.toml instead. -->\n\n# Python\n"));
    let section = r#"
## structured-concurrency

**Run concurrent work in a TaskGroup**

Core rule, checked by ast-grep.

When one task fails, a TaskGroup cancels the others and reports every error.
With gather, the other tasks keep running after the first failure.

Bad:

```python
"""Load records."""

import asyncio


async def load_all(first, second) -> tuple[str, str]:
    """Load both records."""
    return await asyncio.gather(first(), second())
```

Good:

```python
"""Load records."""
"#;
    assert!(page.contains(section), "{page}");
}

/// A shared rule can have a different check in each language.
#[test]
fn a_shared_rule_is_shown_for_the_repos_languages() {
    let guard_clauses = |language| {
        let page = set_up("", &[language]).read("docs/style/shared.md");
        let (_, rest) = page.split_once("\n## guard-clauses\n").expect("the page has the rule");
        rest.split("\n## ").next().unwrap().to_owned()
    };
    let python = guard_clauses(Language::Python);
    assert!(python.contains("Guideline, checked by a reviewer."), "{python}");
    assert!(
        python.contains("```python\n") && !python.contains("```go\n"),
        "{python}"
    );
    let go = guard_clauses(Language::Go);
    assert!(go.contains("Guideline, checked by golangci-lint."), "{go}");
    assert!(go.contains("```go\n") && !go.contains("```python\n"), "{go}");
}

#[test]
fn a_page_goes_with_its_last_rule() {
    let repo = set_up("addons = [\"docs\"]\n", &[Language::Python]);
    assert!(repo.has("docs/style/docs.md"));
    let off = "\n[[exception]]\nrule = \"python/pathlib\"\nreason = \"A prototype.\"\n";
    repo.write("stan.toml", &(config(&[Language::Python]) + off));
    apply(&repo);
    assert!(!repo.has("docs/style/docs.md"));
    assert!(!repo.read("docs/style/python.md").contains("## pathlib\n"));
}

/// Agents always load it, so it has to stay short.
#[test]
fn the_agents_section_has_at_most_30_lines() {
    let languages = [Language::Python, Language::Typescript, Language::Go];
    let section = set_up(EVERYTHING, &languages).read(AGENTS);
    assert!(section.lines().count() <= 30, "{section}");
}

#[test]
fn the_agents_section_names_the_core_rules_that_no_tool_checks() {
    let section = set_up("features = [\"agents\"]\n", &[Language::Python]).read(AGENTS);
    assert!(section.contains("(`shared/test-behavior`)\n"), "{section}");
    // A guideline, a rule that a tool checks in Python, and one for another language.
    for rule in ["guard-clauses", "no-pass-through-wrappers", "validate-external-input"] {
        assert!(!section.contains(rule), "{rule}: {section}");
    }
}

#[test]
fn text_around_the_agents_section_is_kept() {
    let with = "features = [\"agents\"]\n".to_owned() + &config(&[]);
    let repo = Repo::new(&[("stan.toml", &with), (AGENTS, OWN)]);
    apply(&repo);
    let first = repo.read(AGENTS);
    assert!(first.starts_with(&format!("{OWN}\n<!-- stan:start -->\n")), "{first}");
    assert!(first.ends_with("\n<!-- stan:end -->\n"), "{first}");
    repo.write(AGENTS, &(first.clone() + "\nMore.\n"));
    apply(&repo);
    assert_eq!(repo.read(AGENTS), first + "\nMore.\n");

    // Without the feature, only stan's part goes.
    repo.write("stan.toml", &config(&[]));
    apply(&repo);
    assert_eq!(repo.read(AGENTS), format!("{OWN}\nMore.\n"));
}

/// In Markdown, lines without an empty one between them are one paragraph.
#[test]
fn removing_the_agents_section_keeps_the_text_around_it_apart() {
    let with = "features = [\"agents\"]\n".to_owned() + &config(&[]);
    // The lines above and below the section, and what is left without it.
    let cases = [
        ("Above.\n\n", "Below.\n", "Above.\n\nBelow.\n"),
        ("Above.\n", "Below.\n", "Above.\n\nBelow.\n"),
        ("Above.\n\n", "\nBelow.\n", "Above.\n\nBelow.\n"),
        ("Above.\n", "\nBelow.\n", "Above.\n\nBelow.\n"),
        ("", "Below.\n", "Below.\n"),
        ("Above.\n\n", "", "Above.\n"),
    ];
    for (above, below, left) in cases {
        let section = "<!-- stan:start -->\n<!-- stan:end -->\n";
        let repo = Repo::new(&[("stan.toml", &with), (AGENTS, &format!("{above}{section}{below}"))]);
        apply(&repo);
        assert!(repo.read(AGENTS).contains("## Code rules\n"));
        repo.write("stan.toml", &config(&[]));
        apply(&repo);
        assert_eq!(repo.read(AGENTS), left, "{above:?} {below:?}");
    }
}

#[test]
fn an_agents_file_with_nothing_but_the_section_goes_with_it() {
    let repo = set_up("features = [\"agents\"]\n", &[]);
    assert!(repo.has(AGENTS));
    repo.write("stan.toml", &config(&[]));
    apply(&repo);
    assert!(!repo.has(AGENTS));
}

/// Many repos link this file to the one of another agent.
#[test]
fn without_the_feature_the_agents_file_is_left_alone() {
    let repo = Repo::new(&[("stan.toml", &config(&[])), ("CLAUDE.md", OWN)]);
    repo.link(AGENTS, "CLAUDE.md");
    apply(&repo);
    assert_eq!(repo.read("CLAUDE.md"), OWN);
    repo.remove(AGENTS);
    repo.write(AGENTS, "");
    apply(&repo);
    assert_eq!(repo.read(AGENTS), "");
}

/// A repo that stan has set up. `more` goes at the start of its stan.toml.
fn set_up(more: &str, languages: &[Language]) -> Repo {
    let repo = Repo::new(&[("stan.toml", &(more.to_owned() + &config(languages)))]);
    apply(&repo);
    repo
}
