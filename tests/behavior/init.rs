//! `stan init`: what it finds in a repo, what it asks, and the stan.toml it writes.

use crate::examples::apply;
use crate::support::{Repo, VERSION, press, stan};

const DONE: &str = "Wrote stan.toml. Next: stan apply";
const NOTES: (&str, &str) = ("src/notes.py", "\"\"\"Notes.\"\"\"\n");
const TESTS: (&str, &str) = ("tests/test_notes.py", "\"\"\"Test notes.\"\"\"\n");

#[test]
fn what_stan_finds_is_enough_to_go_on() {
    let project = "[project]\nname = \"notes\"\nversion = \"0.1.0\"\nrequires-python = \">=3.13\"\n";
    let ignored = "// Not the repo's own code.\n";
    let repo = Repo::new(&[
        NOTES,
        TESTS,
        ("pyproject.toml", project),
        ("web/main.ts", "// Show notes.\n"),
        // stan never writes this one, and stan check asks for it.
        ("tsconfig.json", "{ \"extends\": \"./tsconfig.stan.json\" }\n"),
        (".gitignore", "other/\n"),
        ("other/main.go", ignored),
    ]);
    let run = repo.stan(&["init", "--yes"]);
    assert_eq!(run.err, "");
    assert_eq!(run.out, format!("{DONE}\n"));
    assert_eq!(run.code, Some(0));
    assert_eq!(
        repo.read("stan.toml"),
        r#"# How stan sets up this repo. After a change here, run stan apply.
version = "VERSION"
preset = "base"
languages = ["python", "typescript"]
features = ["hooks", "ci", "agents", "secrets", "dependencies"]
addons = ["docs"]

[python]
version = "3.13"
source = ["src", "tests"]

[typescript]
runner = "bun"
"#
        .replace("VERSION", VERSION)
    );
    apply(&repo);
    assert_eq!(repo.stan(&["check"]).code, Some(0));
}

#[test]
fn a_terminal_and_options_give_the_same_file() {
    let asked = Repo::new(&[NOTES, TESTS]);
    let mut terminal = asked.terminal(&["init"]);
    terminal.exp_string("set up this repo").unwrap();
    // Python is found, so it is already picked. TypeScript is below it.
    terminal.exp_string("Languages").unwrap();
    press(&mut terminal, "\u{1b}[B \r");
    terminal.exp_string("Python version").unwrap();
    press(&mut terminal, "3.13\r");
    // All of these are already picked, and hooks comes first.
    terminal.exp_string("Features").unwrap();
    press(&mut terminal, " \r");
    terminal.exp_string("Style add-ons").unwrap();
    press(&mut terminal, "\u{1b}[B \r");
    terminal.exp_string(DONE).unwrap();
    terminal.exp_eof().unwrap();

    let given = Repo::new(&[NOTES, TESTS]);
    let run = given.stan(&[
        "init",
        "--languages=typescript,python",
        "--python-version=3.13",
        "--features=dependencies,secrets,agents,ci",
        "--addons=cli,docs",
    ]);
    assert_eq!(run.err, "");
    assert_eq!(run.code, Some(0));
    let text = given.read("stan.toml");
    assert!(
        text.contains("features = [\"ci\", \"agents\", \"secrets\", \"dependencies\"]\n"),
        "{text}"
    );
    assert_eq!(asked.read("stan.toml"), text);
}

#[test]
fn a_terminal_shows_what_each_choice_means() {
    let repo = Repo::new(&[]);
    let mut terminal = repo.terminal(&["init", "--languages", "--features"]);
    terminal.exp_string("Style add-ons").unwrap();
    // Both hints are there, although only one choice can be the current one.
    for text in [
        "docs",
        "Short README",
        "cli",
        "Exit codes",
        "space to pick, enter to continue",
    ] {
        terminal.exp_string(text).unwrap();
    }
    press(&mut terminal, "\r");
    terminal.exp_string(DONE).unwrap();
    terminal.exp_eof().unwrap();
    let text = repo.read("stan.toml");
    let answers = "languages = []\nfeatures = []\naddons = [\"docs\"]\n";
    assert!(text.ends_with(answers), "{text}");
}

#[test]
fn secrets_without_a_place_to_run_are_refused() {
    let problem = "secrets needs hooks or ci as well, because one of those runs the search";
    let repo = Repo::new(&[]);
    let run = repo.stan(&["init", "--yes", "--features=secrets"]);
    assert_eq!(run.err, format!("stan: {problem}\n"));
    assert_eq!(run.code, Some(2));
    assert!(!repo.has("stan.toml"));

    // Nobody should answer questions first, and then lose the answers.
    let mut terminal = repo.terminal(&["init", "--features=secrets"]);
    let before = terminal.exp_string(problem).unwrap();
    assert!(!before.contains("Languages"), "{before}");
    terminal.exp_eof().unwrap();

    // A terminal asks again, and keeps what was picked.
    let mut terminal = repo.terminal(&["init", "--languages", "--addons"]);
    terminal.exp_string("Features").unwrap();
    press(&mut terminal, " \u{1b}[B \r");
    terminal.exp_string(problem).unwrap();
    terminal.exp_string("Features").unwrap();
    press(&mut terminal, "\u{1b}[A \r");
    terminal.exp_string(DONE).unwrap();
    terminal.exp_eof().unwrap();
    let text = repo.read("stan.toml");
    let features = "features = [\"ci\", \"agents\", \"secrets\", \"dependencies\"]\n";
    assert!(text.contains(features), "{text}");
}

#[test]
fn the_python_version_comes_from_the_repo() {
    let cases = [
        (required(">=3.12"), "", "3.12"),
        (required("<4, >=3.11.4"), "3.14\n", "3.11"),
        (required(">3.11"), "3.14\n", "3.11"),
        (required(">=3.9,>=3.11"), "", "3.11"),
        (required("~=3.13"), "", "3.13"),
        (required("==3.14.*"), "", "3.14"),
        (required("===3.12.1"), "3.14\n", "3.12"),
        (required("<4, !=3.12.1"), "3.13\n", "3.13"),
        ("[project]\nname = \"notes\"\n".to_owned(), "3.13.2\n", "3.13"),
        (String::new(), "# The version we deploy.\n\n3.13\n", "3.13"),
    ];
    for (project, pinned, version) in cases {
        let repo = Repo::new(&[NOTES, ("pyproject.toml", &project), (".python-version", pinned)]);
        let run = repo.stan(&["init", "--yes"]);
        assert_eq!(run.err, "", "{project}{pinned}");
        let text = repo.read("stan.toml");
        assert!(
            text.contains(&format!("[python]\nversion = \"{version}\"\n")),
            "{project}{pinned}{text}"
        );
    }
}

/// The version in .python-version can be newer than what requires-python allows, so it is no way out.
#[test]
fn a_python_version_that_stan_cannot_use_is_named() {
    let cases = [
        (required(">=3"), "3.14\n", "requires-python in pyproject.toml: '3'"),
        (required("==3.*"), "3.14\n", "requires-python in pyproject.toml: '3.*'"),
        (required(">=3.6"), "3.14\n", "requires-python in pyproject.toml: '3.6'"),
        (
            required(">=2.7, >=3.11"),
            "",
            "requires-python in pyproject.toml: '2.7'",
        ),
        (String::new(), "pypy3.10-7.3.12\n", ".python-version: 'pypy3.10-7.3.12'"),
    ];
    let known = "is not a Python version from 3.7 to 3.15";
    let mut cases: Vec<_> = cases
        .into_iter()
        .map(|(project, pinned, place)| (project, pinned, format!("{place} {known}")))
        .collect();
    let unnamed = "this repo doesn't say which Python it needs";
    cases.push((required("<4"), "", unnamed.to_owned()));
    cases.push((String::new(), "", unnamed.to_owned()));
    for (project, pinned, problem) in cases {
        let repo = Repo::new(&[NOTES, ("pyproject.toml", &project), (".python-version", pinned)]);
        let run = repo.stan(&["init", "--yes"]);
        assert_eq!(
            run.err,
            format!("stan: {problem}; pass --python-version, such as 3.14\n")
        );
        assert_eq!(run.code, Some(2));
        assert!(!repo.has("stan.toml"));
    }

    // A terminal says it too, and then asks.
    let repo = Repo::new(&[NOTES, ("pyproject.toml", &required(">=3"))]);
    let mut terminal = repo.terminal(&["init", "--languages=python", "--features", "--addons"]);
    terminal.exp_string("'3' is not a Python version").unwrap();
    terminal.exp_string("Python version").unwrap();
    press(&mut terminal, "3.12\r");
    terminal.exp_string(DONE).unwrap();
    terminal.exp_eof().unwrap();
    assert!(repo.read("stan.toml").contains("version = \"3.12\"\n"));
}

#[test]
fn a_python_version_without_python_is_refused() {
    for languages in [&[][..], &["--languages=go"]] {
        let repo = Repo::new(&[]);
        let run = repo.stan(&[&["init", "--yes", "--python-version=3.13"], languages].concat());
        assert_eq!(run.err, "stan: --python-version needs python in --languages\n");
        assert_eq!(run.code, Some(2));
        assert!(!repo.has("stan.toml"));
    }
}

/// Go keeps copies of other people's modules in vendor, and stan keeps every tool away from it.
#[test]
fn vendored_code_in_a_go_repo_is_not_the_repos_own() {
    let theirs = [
        ("vendor/x/gen.py", "\"\"\"Theirs.\"\"\"\n"),
        ("vendor/y/main.ts", "// Theirs.\n"),
    ];
    let repo = Repo::new(&theirs);
    repo.write("main.go", "// Package main runs.\npackage main\n");
    let run = repo.stan(&["init", "--yes"]);
    assert_eq!(run.err, "");
    assert!(repo.read("stan.toml").contains("languages = [\"go\"]\n"));

    repo.remove("stan.toml");
    repo.write(TESTS.0, TESTS.1);
    let run = repo.stan(&["init", "--yes", "--python-version=3.14"]);
    assert_eq!(run.err, "");
    let text = repo.read("stan.toml");
    assert!(text.contains("languages = [\"python\", \"go\"]\n"), "{text}");
    assert!(text.contains("\nsource = [\"tests\"]\n"), "{text}");

    // In any other repo, the name says nothing.
    let repo = Repo::new(&theirs);
    let run = repo.stan(&["init", "--yes", "--python-version=3.14"]);
    assert_eq!(run.err, "");
    let text = repo.read("stan.toml");
    assert!(text.contains("languages = [\"python\", \"typescript\"]\n"), "{text}");
}

/// Without them, the repo would lose the checks that it had before stan.
#[test]
fn the_scripts_in_package_json_are_kept() {
    let install = "bun install --frozen-lockfile";
    let lint = format!("lint_extra = [\"{install}\", \"bun run lint\"]\n");
    let test = format!("test = \"{install} && bun run test\"\n");
    let cases = [
        (
            r#"{ "scripts": { "lint": "stylelint '**/*.css'", "test": "bun run build && bun test" } }"#,
            format!("\n[commands]\n{lint}{test}"),
        ),
        // stan runs this one anyway.
        (
            r#"{ "scripts": { "lint": "stylelint '**/*.css'", "test": "bun test" } }"#,
            format!("\n[commands]\n{lint}"),
        ),
        (
            r#"{ "scripts": { "test": "bun test --coverage" } }"#,
            format!("\n[commands]\n{test}"),
        ),
        // bun test alone would skip these.
        (
            r#"{ "scripts": { "pretest": "bun build.ts", "test": "bun test" } }"#,
            format!("\n[commands]\n{test}"),
        ),
        (
            r#"{ "scripts": { "test": "bun test", "posttest": "bun clean.ts" } }"#,
            format!("\n[commands]\n{test}"),
        ),
        // stan runs Biome itself, and the repo's own version may not know the settings that stan writes.
        (r#"{ "scripts": { "lint": "biome check ." } }"#, String::new()),
        (r#"{ "scripts": { "lint": "biome ci" } }"#, String::new()),
        (
            r#"{ "scripts": { "prelint": "stylelint '**/*.css'", "lint": "biome lint" } }"#,
            format!("\n[commands]\n{lint}"),
        ),
        (
            r#"{ "scripts": { "lint": "biome check . && stylelint '**/*.css'" } }"#,
            format!("\n[commands]\n{lint}"),
        ),
        // These would start themselves again and again.
        (
            r#"{ "scripts": { "prelint": "bun build.ts", "lint": "mise run lint", "test": "mise run test" } }"#,
            String::new(),
        ),
        (
            r#"{ "scripts": { "lint": "mise r lint", "test": "mise r test" } }"#,
            String::new(),
        ),
        (
            r#"{ "scripts": { "lint": "mise lint", "test": "mise test" } }"#,
            String::new(),
        ),
        (
            r#"{ "scripts": { "lint": "mise tasks run lint", "test": "mise tasks run test" } }"#,
            String::new(),
        ),
        // Another task of the repo's own is not a loop.
        (
            r#"{ "scripts": { "lint": "mise run css", "test": "mise run e2e" } }"#,
            format!("\n[commands]\n{lint}{test}"),
        ),
        (r#"{ "scripts": { "build": "bun build.ts" } }"#, String::new()),
        (r#"{ "name": "notes" }"#, String::new()),
    ];
    for (package, commands) in cases {
        let repo = Repo::new(&[("main.ts", "// Show notes.\n"), ("package.json", package)]);
        let run = repo.stan(&["init", "--yes"]);
        assert_eq!(run.err, "", "{package}");
        let text = repo.read("stan.toml");
        let end = format!("[typescript]\nrunner = \"bun\"\n{commands}");
        assert!(text.ends_with(&end), "{package}: {text}");
        apply(&repo);
    }
}

/// A test command in stan.toml replaces those of every language, so the Python tests would stop running.
#[test]
fn a_test_script_does_not_replace_the_tests_of_another_language() {
    let package = r#"{ "scripts": { "lint": "stylelint '**/*.css'", "test": "bun run build && bun test" } }"#;
    let repo = Repo::new(&[NOTES, ("web/main.ts", "// Show notes.\n"), ("package.json", package)]);
    let run = repo.stan(&["init", "--yes", "--python-version=3.14"]);
    assert_eq!(run.err, "");
    let text = repo.read("stan.toml");
    assert!(text.contains("\"bun run lint\"]\n"), "{text}");
    assert!(!text.contains("\ntest = "), "{text}");
}

/// Only a TypeScript repo gets Bun, which runs the scripts.
#[test]
fn package_json_is_not_read_without_typescript() {
    let repo = Repo::new(&[NOTES, ("package.json", "{")]);
    let run = repo.stan(&["init", "--yes", "--python-version=3.14"]);
    assert_eq!(run.err, "");
    assert!(!repo.read("stan.toml").contains("[commands]"));

    let run = Repo::new(&[("main.ts", "// Show notes.\n"), ("package.json", "{")]).stan(&["init", "--yes"]);
    assert!(run.err.starts_with("stan: package.json: "), "{}", run.err);
    assert_eq!(run.code, Some(2));
}

/// ty stops at a folder that isn't there, and Ruff needs the folder above a package to know that it is the repo's own.
#[test]
fn the_source_folders_cover_all_python_code() {
    let cases = [
        (&["src/notes/load.py"][..], "\"src\""),
        (&["src/a.py", "tests/test_a.py"], "\"src\", \"tests\""),
        (&["notes/load.py", "tests/test_load.py"], "\".\", \"tests\""),
        (&["src/a.py", "scripts/release.py"], "\".\", \"src\""),
        (&["a.py"], "\".\""),
        (&[], "\".\""),
    ];
    for (paths, expected) in cases {
        let repo = Repo::new(&[]);
        for path in paths {
            repo.write(path, "\"\"\"A sample.\"\"\"\n");
        }
        let run = repo.stan(&["init", "--yes", "--languages=python", "--python-version=3.14"]);
        assert_eq!(run.err, "", "{paths:?}");
        let text = repo.read("stan.toml");
        assert!(
            text.contains(&format!("\nsource = [{expected}]\n")),
            "{paths:?}: {text}"
        );
    }
}

#[test]
fn the_file_goes_to_the_root_of_the_repo() {
    let repo = Repo::new(&[("web/main.ts", "// Show notes.\n")]);
    let run = stan(&repo.root().join("web"), &["init", "--yes"]);
    assert_eq!(run.err, "");
    assert!(repo.read("stan.toml").contains("languages = [\"typescript\"]\n"));
    assert!(!repo.has("web/stan.toml"));
}

#[test]
fn an_existing_file_is_kept() {
    let own = "version = \"0.1.0\"\npreset = \"base\"\nlanguages = []\n";
    let message = "stan: this repo already has a stan.toml; change that one, then run stan apply";
    let repo = Repo::new(&[("stan.toml", own)]);
    let run = repo.stan(&["init", "--yes"]);
    assert_eq!(run.err, format!("{message}\n"));
    assert_eq!(run.code, Some(2));
    assert_eq!(repo.read("stan.toml"), own);

    // Someone else can also write it while stan asks.
    repo.remove("stan.toml");
    let mut terminal = repo.terminal(&["init", "--languages", "--features"]);
    terminal.exp_string("Style add-ons").unwrap();
    repo.write("stan.toml", own);
    press(&mut terminal, "\r");
    terminal.exp_string(message).unwrap();
    terminal.exp_eof().unwrap();
    assert_eq!(repo.read("stan.toml"), own);

    repo.remove("stan.toml");
    repo.link("stan.toml", "../missing.toml");
    let run = repo.stan(&["init", "--yes"]);
    let message = "stan doesn't write through symlinks; replace it with a real file or folder";
    assert_eq!(run.err, format!("stan: stan.toml: {message}\n"));
    assert!(!repo.has("../missing.toml"));
}

#[test]
fn nothing_is_written_without_an_answer() {
    let repo = Repo::new(&[]);
    // Without a terminal, one open question is enough to stop.
    let run = repo.stan(&["init", "--languages", "--features"]);
    let message = "there is no terminal to ask in, so nothing was written; pass --yes for the answers stan preselects";
    assert_eq!(run.err, format!("stan: {message}\n"));
    assert_eq!(run.code, Some(2));

    let mut terminal = repo.terminal(&["init"]);
    terminal.exp_string("Languages").unwrap();
    press(&mut terminal, "\u{3}");
    terminal.exp_string("Nothing was written.").unwrap();
    terminal.exp_eof().unwrap();
    assert!(!repo.has("stan.toml"));
}

#[test]
fn a_folder_outside_a_git_repo_is_refused() {
    let folder = tempfile::tempdir().unwrap();
    let run = stan(folder.path(), &["init", "--yes"]);
    assert_eq!(run.err, "stan: this folder isn't in a git repo; run git init first\n");
    assert_eq!(run.code, Some(2));
    assert!(!folder.path().join("stan.toml").exists());
}

/// A pyproject.toml with this requires-python.
fn required(text: &str) -> String {
    format!("[project]\nname = \"notes\"\nrequires-python = \"{text}\"\n")
}
