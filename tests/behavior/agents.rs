//! stan's section of `AGENTS.md`, and the commands that it sends agents to.

use stan::config::Language;

use crate::examples::{apply, config, mise};
use crate::support::Repo;

const EVERYTHING: &str =
    "features = [\"hooks\", \"ci\", \"agents\", \"secrets\", \"dependencies\"]\naddons = [\"docs\", \"cli\"]\n";
const AGENTS: &str = "AGENTS.md";
const OWN: &str = "# Notes\n\nBe kind.\n";

/// Agents always load it, so it has to stay short, however many rules the repo has.
#[test]
fn the_agents_section_has_at_most_10_lines() {
    let languages = Language::ALL;
    let section = set_up(EVERYTHING, &languages).read(AGENTS);
    assert!(section.lines().count() <= 10, "{section}");
}

/// An agent may not have stan itself, only mise.
#[test]
fn mise_runs_stan_for_a_repo() {
    let repo = set_up("", &[Language::Python]);
    let explained = mise(&repo, &["run", "stan", "explain", "pathlib"]);
    assert_eq!(explained.code, Some(0), "{}", explained.err);
    assert_eq!(explained.out, repo.stan(&["explain", "pathlib"]).out);

    // mise would otherwise print its own help.
    let help = mise(&repo, &["run", "stan", "review", "--help"]);
    assert_eq!(help.out, repo.stan(&["review", "--help"]).out);

    // The options and the exit code go through too.
    let unknown = mise(&repo, &["run", "stan", "review", "--base", "nope"]);
    assert_ne!(unknown.code, Some(0));
    assert!(unknown.err.contains("stan: --base nope: "), "{}", unknown.err);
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
