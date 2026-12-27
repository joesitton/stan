//! Hooks, commit messages, secrets and CI, in a repo that works without stan.

use std::env;
use std::fs::{self, Permissions};
use std::os::unix::fs::PermissionsExt;
use std::process::{self, Command};

use stan::config::Language;
use stan::rules::{self, Enforcement, Rule};

use crate::examples::{apply, config, with_tools};
use crate::support::{Repo, Run, VERSION, finish};

const FEATURES: &str = "features = [\"hooks\", \"ci\", \"secrets\", \"dependencies\"]\n";

const CHECK: &str = ".github/workflows/stan.yml";
const TITLE: &str = ".github/workflows/stan-pr-title.yml";

const NOTES: &str = "\"\"\"Notes.\"\"\"\n";

/// Commands of the repo's own: its tests fail when there is a file called broken.
const COMMANDS: &str = "\n[commands]\ntypecheck = \"true\"\ntest = \"test ! -e broken\"\n";

/// A script that makes a repo in a folder of its own.
const OWN_REPO: &str = "cd \"$(mktemp -d)\" || exit 1
git init --quiet .
git config user.name Script
git config user.email script@example.com
echo test > a.txt
git add a.txt
git commit --quiet --message 'from the script'
";

/// A workflow with an action that isn't pinned.
const UNPINNED: &str = "name: Notes
on: push
permissions: {}
jobs:
  notes:
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@v7
";

const SAMPLES: &str = r#"
[[exception]]
rule = "shared/no-secrets"
paths = ["samples/**"]
reason = "Tokens that never worked."
"#;

#[test]
fn hooks_block_a_commit_that_breaks_a_rule() {
    let repo = hooked("");
    repo.write("src/notes.py", NOTES);
    assert_eq!(commit(&repo, "feat: add notes"), Ok(()));

    repo.write("src/notes.py", "\"\"\"More notes.\"\"\"\n");
    assert_blocked(&repo, "add more notes", "Missing type");
    repo.write("src/notes.py", "\"\"\"Notes.\"\"\"\n\nimport os\n");
    assert_blocked(&repo, "feat: add more notes", "F401");
    repo.write("src/notes.py", NOTES);

    // git shows no diff for the last two on its own.
    repo.write(".gitattributes", "*.json -diff\n");
    for (path, end) in [("notes.txt", "\n"), ("notes.json", "\n"), ("notes.bin", "\0\n")] {
        repo.write(path, &format!("token = \"{}\"{end}", token()));
        let shown = assert_blocked(&repo, "feat: add a token", "github-pat");
        assert!(!shown.contains("ghp_"), "{shown}");
        repo.remove(path);
    }

    repo.write(".github/workflows/notes.yml", UNPINNED);
    assert_blocked(&repo, "ci: check notes", "unpinned-uses");
    repo.remove(".github/workflows/notes.yml");

    repo.write("notes.txt", "Notes.\n");
    assert_eq!(commit(&repo, "docs: describe notes"), Ok(()));
}

#[test]
fn a_push_runs_the_tests() {
    let repo = hooked(COMMANDS);
    git(&repo, &["init", "--quiet", "--bare", "../remote"]);
    let push = |repo: &Repo| git(repo, &["push", "--quiet", "../remote", "HEAD:main"]);
    repo.write("broken", "");
    assert_eq!(commit(&repo, "feat: start"), Ok(()));
    assert_ne!(push(&repo).code, Some(0));
    repo.remove("broken");
    let pushed = push(&repo);
    assert_eq!(pushed.code, Some(0), "{}{}", pushed.out, pushed.err);
}

/// In a linked worktree, git tells its hooks which repo they run in. A command that makes a repo of its own, as many tests
/// do, would then work on that one instead.
#[test]
fn hooks_keep_the_repos_commands_away_from_the_real_repo() {
    let repo = hooked("\n[commands]\nlint_extra = [\"sh own.sh\"]\ntypecheck = \"sh own.sh\"\ntest = \"sh own.sh\"\n");
    repo.write("own.sh", OWN_REPO);
    assert_eq!(commit(&repo, "feat: start"), Ok(()));
    git(&repo, &["worktree", "add", "--quiet", "-b", "linked", "../linked"]);
    repo.write("../linked/notes.txt", "Notes.\n");
    let linked = |arguments: &[&str]| {
        let run = git(&repo, &[&["-C", "../linked"], arguments].concat());
        assert_eq!(run.code, Some(0), "{}{}", run.out, run.err);
        run.out
    };
    linked(&["add", "--all"]);
    linked(&["commit", "--quiet", "--message", "docs: write notes"]);
    git(&repo, &["init", "--quiet", "--bare", "../remote"]);
    linked(&["push", "--quiet", "../remote", "HEAD:main"]);
    assert_eq!(linked(&["log", "--format=%s"]), "docs: write notes\nfeat: start\n");
    assert_eq!(linked(&["config", "user.name"]), "Test\n");
}

/// Teammates can have no stan, or another version. Only the one that wrote the files can judge them, so mise gets it.
#[test]
fn hooks_check_for_drift_with_the_stan_of_the_repo() {
    let repo = hooked("");
    assert_eq!(commit(&repo, "feat: start"), Ok(()));
    let ignored = repo.read(".gitignore");
    repo.write(".gitignore", &ignored.replace(".idea/\n", ""));
    let drift = "stan's section doesn't match stan.toml";
    assert_blocked(&repo, "chore: ignore less", drift);

    let bin = repo.root().join("../bin");
    repo.write("../bin/stan", "#!/bin/sh\necho 'stan 9.9.9'\n");
    fs::set_permissions(bin.join("stan"), Permissions::from_mode(0o755)).unwrap();
    let path = format!("{}:{}", bin.display(), env::var("PATH").unwrap());
    let mut git = Command::new("git");
    git.args(["commit", "--message", "chore: ignore less"])
        .env("PATH", path);
    let other = finish(&mut with_tools(&repo, git));
    let shown = other.out + &other.err;
    assert_eq!(other.code, Some(1), "{shown}");
    assert!(shown.contains(drift), "{shown}");
}

/// git writes this message itself, and it has no type.
#[test]
fn hooks_allow_a_merge() {
    let repo = hooked("");
    assert_eq!(commit(&repo, "feat: start"), Ok(()));
    git(&repo, &["branch", "side"]);
    repo.write("here.txt", "Here.\n");
    assert_eq!(commit(&repo, "docs: write here"), Ok(()));
    git(&repo, &["checkout", "--quiet", "side"]);
    repo.write("there.txt", "There.\n");
    assert_eq!(commit(&repo, "docs: write there"), Ok(()));
    let merged = git(&repo, &["merge", "--no-edit", "-"]);
    assert_eq!(merged.code, Some(0), "{}{}", merged.out, merged.err);
}

#[test]
fn every_commit_message_example_is_judged_right() {
    let repo = hooked("");
    let rules = rules::load().unwrap();
    for rule in rules.iter().filter(|rule| is_about_messages(rule)) {
        for (examples, is_good) in [(&rule.good, true), (&rule.bad, false)] {
            for example in examples {
                let title = example.code.lines().next().unwrap();
                let variables = [("TITLE", title), ("AUTHOR", "someone")];
                let run = script(&repo, TITLE, "Check the title", &variables);
                assert_eq!(run.code == Some(0), is_good, "{title}: {}{}", run.out, run.err);
            }
        }
    }
}

/// Dependabot only shortens a long title for the commit, and not for the pull request.
#[test]
fn a_long_title_from_dependabot_is_fine() {
    let repo = hooked("");
    let title = "ci: bump actions/upload-pages-artifact from 4.0.0 to 5.0.0 in the actions group";
    for (author, code) in [("dependabot[bot]", 0), ("someone", 1)] {
        let variables = [("TITLE", title), ("AUTHOR", author)];
        let run = script(&repo, TITLE, "Check the title", &variables);
        assert_eq!(run.code, Some(code), "{author}: {}{}", run.out, run.err);
    }
}

#[test]
fn ci_finds_a_secret_in_the_new_commits() {
    let repo = hooked(SAMPLES);
    let step = "Look for secrets in the new commits";
    let scan = |before: &str| script(&repo, CHECK, step, &[("BEFORE", before)]);
    let commit = |message: &str| {
        git(&repo, &["add", "--all"]);
        git(&repo, &["commit", "--quiet", "--no-verify", "--message", message]);
        git(&repo, &["rev-parse", "HEAD"]).out.trim().to_owned()
    };
    let start = commit("feat: start");
    repo.write("samples/token.txt", &token());
    commit("test: add a sample");
    let clean = scan(&start);
    assert_eq!(clean.code, Some(0), "{}{}", clean.out, clean.err);

    // Deleting a secret doesn't take it out of the history.
    repo.write("token.txt", &token());
    let leak = commit("feat: add a token");
    repo.remove("token.txt");
    commit("fix: remove the token");
    for before in [start.as_str(), "0000000000000000000000000000000000000000"] {
        let found = scan(before);
        assert_eq!(found.code, Some(1), "{before}: {}{}", found.out, found.err);
        assert!(found.out.contains("token.txt"), "{}", found.out);
        assert!(!found.out.contains("ghp_"), "{}", found.out);
    }
    assert_eq!(scan(&leak).code, Some(0));

    // Someone can also add one while solving a conflict.
    git(&repo, &["checkout", "--quiet", "-b", "side", &leak]);
    repo.write("notes.txt", "Side.\n");
    commit("docs: write on the side");
    git(&repo, &["checkout", "--quiet", "-"]);
    repo.write("notes.txt", "Main.\n");
    let before = commit("docs: write on main");
    git(&repo, &["merge", "side"]);
    repo.write("notes.txt", &token());
    commit("Merge side");
    assert_eq!(scan(&before).code, Some(1));
}

/// Without its feature, a repo gets neither the file nor the tool.
#[test]
fn a_feature_that_is_off_leaves_nothing() {
    let repo = Repo::new(&[("stan.toml", &config(&[]))]);
    apply(&repo);
    for path in ["lefthook.yml", "committed.toml", ".github", ".stan"] {
        assert!(!repo.has(path), "{path}");
    }
    let mise = repo.read(".mise/conf.d/stan.toml");
    for tool in ["lefthook", "committed", "betterleaks", "actionlint", "zizmor"] {
        assert!(!mise.contains(tool), "{mise}");
    }
}

/// Not every teammate has stan, so CI gets the version that wrote the files. It asks GitHub for that one, because mise's
/// own version service doesn't know a new release right away. Without a token, GitHub refuses that when other jobs behind
/// the same address have asked too often. No other step gets the token.
#[test]
fn ci_checks_for_drift() {
    let stan = format!("MISE_VERSIONS_HOST_EXCLUDE=joesitton/stan mise exec github:joesitton/stan@{VERSION} -- stan");
    let token = "MISE_GITHUB_TOKEN: ${{ github.token }}";
    let step = format!("      - run: {stan} check\n        env:\n          {token}\n      - run: mise run lint\n");
    let ci = hooked("").read(CHECK);
    assert!(ci.contains(&step), "{ci}");
    assert_eq!(ci.matches("github.token").count(), 1, "{ci}");
}

#[test]
fn macos_joins_ci_on_request() {
    let repo = hooked("");
    assert!(repo.read(CHECK).contains("os: [ubuntu-latest]\n"));
    let config = format!("{FEATURES}{}\n[ci]\nmacos = true\n", config(&[]));
    repo.write("stan.toml", &config);
    apply(&repo);
    assert!(repo.read(CHECK).contains("os: [ubuntu-latest, macos-latest]\n"));
}

pub fn is_about_messages(rule: &Rule) -> bool {
    let mut parts = rule.enforce.iter();
    parts.any(|part| matches!(part, Enforcement::Committed { .. }))
}

/// Run a step of a workflow as GitHub would.
pub fn script(repo: &Repo, workflow: &str, step: &str, variables: &[(&str, &str)]) -> Run {
    let text = repo.read(workflow);
    let step = format!("- name: {step}\n");
    let (_, rest) = text.split_once(&step).expect("the workflow has the step");
    let (_, rest) = rest.split_once("        run: |\n").expect("the step has a script");
    let lines = rest.lines().map_while(|line| line.strip_prefix("          "));
    let script = lines.collect::<Vec<_>>().join("\n");
    let mut bash = Command::new("bash");
    bash.args(["-e", "-c", &script]).envs(variables.iter().copied());
    finish(&mut with_tools(repo, bash))
}

/// A repo with every feature and its hooks installed. `more` goes at the end of its stan.toml.
fn hooked(more: &str) -> Repo {
    let config = format!("{FEATURES}{}{more}", config(&[Language::Python]));
    let repo = Repo::new(&[("stan.toml", &config)]);
    apply(&repo);
    for [name, value] in [["user.name", "Test"], ["user.email", "test@example.com"]] {
        git(&repo, &["config", name, value]);
    }
    let mut setup = Command::new("mise");
    setup.args(["run", "setup"]);
    let run = finish(&mut with_tools(&repo, setup));
    assert_eq!(run.code, Some(0), "{}{}", run.out, run.err);
    repo
}

/// Run git with hooks that can't find stan. An installed one can be older than the one to test.
fn git(repo: &Repo, arguments: &[&str]) -> Run {
    let path = env::var_os("PATH").unwrap();
    let folders = env::split_paths(&path).filter(|folder| !folder.join("stan").exists());
    let mut git = Command::new("git");
    git.args(arguments).env("PATH", env::join_paths(folders).unwrap());
    finish(&mut with_tools(repo, git))
}

/// Commit every change. An error holds what the hooks printed.
fn commit(repo: &Repo, message: &str) -> Result<(), String> {
    git(repo, &["add", "--all"]);
    let run = git(repo, &["commit", "--quiet", "--message", message]);
    match run.code {
        Some(0) => Ok(()),
        _ => Err(run.out + &run.err),
    }
}

/// Check that hooks stop a commit and print the reason. Returns all that they printed.
#[track_caller]
fn assert_blocked(repo: &Repo, message: &str, reason: &str) -> String {
    let shown = commit(repo, message).expect_err("the hooks stop the commit");
    assert!(shown.contains(reason), "{shown}");
    shown
}

/// A made-up GitHub token. It is put together here, so that no file in this repo holds one.
fn token() -> String {
    let letters = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789";
    let mut state = process::id();
    let random = (0..36).map(|_| {
        state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        char::from(letters[state as usize / 256 % letters.len()])
    });
    format!("ghp_{}", random.collect::<String>())
}
