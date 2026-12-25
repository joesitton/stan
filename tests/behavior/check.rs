//! `stan check`: files that drifted from stan.toml, and ways around the rules.

use serde_json::{Value, json};

use crate::support::Repo;

const CONFIG: &str = r#"version = "0.1.0"
preset = "base"
languages = ["python"]
exclude = ["src/gen/**"]

[python]
version = "3.14"
source = ["src"]
"#;

const TYPESCRIPT: &str = r#"version = "0.1.0"
preset = "base"
languages = ["typescript"]

[typescript]
runner = "bun"
"#;

/// A tsconfig.json that keeps stan's settings.
const STRICT: &str = "{ \"extends\": \"./tsconfig.stan.json\" }\n";

const RUFF: &str = "ruff.toml";
const MISE: &str = ".config/mise/conf.d/stan.toml";
const CLEAN: &str = "ok  This repo matches stan.toml.\n";

/// Ruff settings that would replace stan's.
const OTHER_RULES: &str = "[tool.ruff.lint]\nselect = [\"D100\"]\n";

#[test]
fn a_repo_right_after_apply_is_clean() {
    let repo = applied();
    let run = repo.stan(&["check"]);
    assert_eq!(run.err, "");
    assert_eq!(run.out, CLEAN);
    assert_eq!(run.code, Some(0));
}

#[test]
fn files_that_drifted_are_reported_and_left_alone() {
    let repo = applied();
    let edited = repo.read(RUFF).replace("120", "200");
    repo.write(RUFF, &edited);
    repo.write(".gitignore", "*.log\n");
    let managed = "# Managed by stan. Change stan.toml instead.\n";
    repo.write(".stan/ast-grep/python/renamed.yml", managed);
    repo.remove("sgconfig.yml");

    let run = repo.stan(&["check"]);
    assert_eq!(run.err, "");
    assert_eq!(
        run.out,
        "4 problems

  .gitignore
  stan's section doesn't match stan.toml
  Run stan apply

  .stan/ast-grep/python/renamed.yml
  No longer needed
  Run stan apply

  ruff.toml
  Doesn't match stan.toml
  Run stan apply; to keep an edit made here, put it in stan.toml first

  sgconfig.yml
  Missing
  Run stan apply
"
    );
    assert_eq!(run.code, Some(1));
    assert_eq!(repo.read(RUFF), edited);
    assert!(!repo.has("sgconfig.yml"));
}

#[test]
fn a_file_stan_did_not_write_is_reported() {
    let repo = applied();
    repo.write(RUFF, "line-length = 80\n");
    let expected = json!([{
        "kind": "unmanaged",
        "path": RUFF,
        "message": "stan didn't write this file",
        "fix": "Run stan apply to replace it",
    }]);
    assert_eq!(problems(&repo), expected);
}

#[test]
fn an_older_version_in_the_config_is_reported() {
    let repo = applied();
    repo.write("stan.toml", &CONFIG.replace("0.1.0", "0.0.9"));
    let expected = json!([{
        "kind": "old-version",
        "path": "stan.toml",
        "message": "Its version is from an older stan",
        "fix": "Run stan apply",
    }]);
    assert_eq!(problems(&repo), expected);
}

#[test]
fn a_ruff_config_that_beats_the_managed_one_is_reported() {
    let repo = applied();
    repo.write(".ruff.toml", "line-length = 80\n");
    repo.write("src/legacy/ruff.toml", "line-length = 80\n");
    repo.write("tools/pyproject.toml", OTHER_RULES);
    let extra = |path, what| {
        json!({
            "kind": "extra-config",
            "path": path,
            "message": "A second Ruff config overrides the managed one",
            "fix": format!("Delete {what} and add an [[exception]] with a reason to stan.toml"),
        })
    };
    let expected = json!([
        extra(".ruff.toml", "it"),
        extra("src/legacy/ruff.toml", "it"),
        extra("tools/pyproject.toml", "its [tool.ruff] table"),
    ]);
    assert_eq!(problems(&repo), expected);
}

#[test]
fn a_ty_config_in_the_root_is_reported() {
    let repo = applied();
    repo.write("ty.toml", "[rules]\nall = \"ignore\"\n");
    repo.write("pyproject.toml", "[tool.ty.rules]\nall = \"ignore\"\n");
    // ty only reads the config of the folder it runs in, which is the root.
    repo.write("src/ty.toml", "[rules]\nall = \"ignore\"\n");
    let extra = |path, what| {
        json!({
            "kind": "extra-config",
            "path": path,
            "message": "A ty config changes what is checked",
            "fix": format!("Delete {what}; ty's settings come from stan.toml"),
        })
    };
    let expected = json!([extra("pyproject.toml", "its [tool.ty] table"), extra("ty.toml", "it")]);
    assert_eq!(problems(&repo), expected);
}

/// conga uses the config nearest to each file, even an empty one.
#[test]
fn a_conga_config_below_the_root_is_reported() {
    let repo = applied();
    let no_rules = "[tool.conga.python]\nrules = []\n";
    repo.write("src/legacy/conga.toml", "");
    repo.write("tools/pyproject.toml", no_rules);
    // In the root, conga reads the managed conga.toml before pyproject.toml.
    repo.write("pyproject.toml", no_rules);
    let extra = |path, what| {
        json!({
            "kind": "extra-config",
            "path": path,
            "message": "A second conga config overrides the managed one",
            "fix": format!("Delete {what} and add an [[exception]] with a reason to stan.toml"),
        })
    };
    let expected = json!([
        extra("src/legacy/conga.toml", "it"),
        extra("tools/pyproject.toml", "its [tool.conga] table"),
    ]);
    assert_eq!(problems(&repo), expected);
}

/// Biome uses the config nearest to each file, and reads biome.json before the managed biome.jsonc.
#[test]
fn a_biome_config_that_beats_the_managed_one_is_reported() {
    let repo = set_up(&[("stan.toml", TYPESCRIPT), ("tsconfig.json", STRICT)]);
    let no_rules = "{ \"root\": false, \"linter\": { \"enabled\": false } }\n";
    // In the root, the managed file wins over .biome.json.
    for path in ["biome.json", ".biome.json", "src/.biome.json", "src/legacy/biome.jsonc"] {
        repo.write(path, no_rules);
    }
    let extra = |path| {
        json!({
            "kind": "extra-config",
            "path": path,
            "message": "A second Biome config overrides the managed one",
            "fix": "Delete it and add an [[exception]] with a reason to stan.toml",
        })
    };
    let expected = ["biome.json", "src/.biome.json", "src/legacy/biome.jsonc"].map(extra);
    assert_eq!(problems(&repo), json!(expected));
}

/// golangci-lint only reads the config in the root, where three other names come before the managed one.
#[test]
fn a_golangci_config_that_beats_the_managed_one_is_reported() {
    let config = "version = \"0.1.0\"\npreset = \"base\"\nlanguages = [\"go\"]\n";
    let repo = set_up(&[("stan.toml", config)]);
    let names = [".golangci.json", ".golangci.toml", ".golangci.yaml"];
    for path in [&names[..], &["internal/.golangci.yaml"]].concat() {
        repo.write(path, "");
    }
    let extra = |path| {
        json!({
            "kind": "extra-config",
            "path": path,
            "message": "A second golangci-lint config overrides the managed one",
            "fix": "Delete it and add an [[exception]] with a reason to stan.toml",
        })
    };
    assert_eq!(problems(&repo), json!(names.map(extra)));
}

#[test]
fn a_tsconfig_that_keeps_the_strict_settings_is_clean() {
    let last = r#"// Comments and trailing commas are fine here.
{
  "extends": ["./base.json", "./tsconfig.stan.json"],
  "compilerOptions": { "strict": true, "target": "ES2022", },
}
"#;
    for tsconfig in [STRICT, last] {
        let repo = set_up(&[("stan.toml", TYPESCRIPT), ("tsconfig.json", tsconfig)]);
        assert_eq!(problems(&repo), json!([]), "{tsconfig}");
    }
}

#[test]
fn a_tsconfig_that_loosens_the_types_is_reported() {
    let repo = set_up(&[("stan.toml", TYPESCRIPT)]);
    let problem = |kind, message, fix| json!([{"kind": kind, "path": "tsconfig.json", "message": message, "fix": fix}]);
    let missing = problem(
        "missing",
        "Missing, so tsc has nothing to check",
        "Create it, with \"extends\": \"./tsconfig.stan.json\"",
    );
    assert_eq!(problems(&repo), missing);

    let not_last = problem(
        "loose-types",
        "Doesn't extend tsconfig.stan.json last",
        "Put \"./tsconfig.stan.json\" at the end of its extends",
    );
    for tsconfig in ["{}", r#"{ "extends": ["./tsconfig.stan.json", "./base.json"] }"#] {
        repo.write("tsconfig.json", tsconfig);
        assert_eq!(problems(&repo), not_last, "{tsconfig}");
    }

    let options = r#""compilerOptions": { "strict": false, "noCheck": true, "target": "ES2022" }"#;
    repo.write(
        "tsconfig.json",
        &format!("{{ \"extends\": \"./tsconfig.stan.json\", {options} }}"),
    );
    let changed = problem(
        "loose-types",
        "Changes stan's setting for noCheck, strict",
        "Delete it there; to check types less strictly, add an [[exception]] with a reason to stan.toml",
    );
    assert_eq!(problems(&repo), changed);
}

#[test]
fn a_tsconfig_that_is_not_json_stops_the_check() {
    let repo = set_up(&[("stan.toml", TYPESCRIPT), ("tsconfig.json", "{ \"extends\": ")]);
    let run = repo.stan(&["check"]);
    assert!(run.err.starts_with("stan: tsconfig.json: "), "{}", run.err);
    assert_eq!(run.out, "");
    assert_eq!(run.code, Some(2));
}

#[test]
fn code_that_an_ignore_file_hides_from_lint_is_reported() {
    for file in [".gitignore", ".ignore"] {
        let repo = applied();
        for path in ["src/a.py", "src/b.py", "src/gen/c.py", "src/data.txt"] {
            repo.write(path, "");
        }
        repo.track();
        let ignored = if repo.has(file) { repo.read(file) } else { String::new() };
        repo.write(file, &format!("{ignored}*.txt\n"));
        assert_eq!(problems(&repo), json!([]), "{file} hides no code yet");

        repo.write(file, &format!("{ignored}src/\n"));
        let expected = json!([{
            "kind": "hidden-code",
            "path": "src/a.py",
            "message": "An ignore file hides 2 files from lint, starting with this one",
            "fix": "Stop ignoring them; generated code goes in exclude in stan.toml",
        }]);
        assert_eq!(problems(&repo), expected, "{file}");
    }
}

#[test]
fn a_workflow_that_an_ignore_file_hides_from_lint_is_reported() {
    let config = "version = \"0.1.0\"\npreset = \"base\"\nlanguages = []\nfeatures = [\"ci\"]\n";
    let repo = set_up(&[("stan.toml", config), (".github/workflows/notes.yml", "")]);
    repo.track();
    let ignored = repo.read(".gitignore");
    repo.write(".gitignore", &format!("{ignored}notes.yml\n"));
    let expected = json!([{
        "kind": "hidden-code",
        "path": ".github/workflows/notes.yml",
        "message": "An ignore file hides this file from lint",
        "fix": "Stop ignoring it; generated code goes in exclude in stan.toml",
    }]);
    assert_eq!(problems(&repo), expected);
}

#[test]
fn a_ruff_config_without_an_effect_is_not_reported() {
    let repo = applied();
    // Ruff reads ruff.toml before a pyproject.toml beside it.
    repo.write("pyproject.toml", OTHER_RULES);
    repo.write("tools/pyproject.toml", "[project]\nname = \"tools\"\n");
    repo.write("src/gen/ruff.toml", "line-length = 80\n");
    // stan's section of .gitignore covers .venv.
    repo.write(".venv/lib/package/ruff.toml", "line-length = 80\n");
    assert_eq!(problems(&repo), json!([]));
}

#[test]
fn commands_and_tool_versions_from_another_file_are_reported() {
    let repo = applied();
    repo.write(
        "mise.toml",
        "[tools]\nruff = \"0.17.7\"\n\n[tasks]\nlint = \"true\"\ntest = \"make test\"\n",
    );
    let expected = json!([
        {
            "kind": "redefined-command",
            "path": "mise.toml",
            "message": "Replaces stan's lint command",
            "fix": "Delete it there; extra checks go in lint_extra under [commands] in stan.toml",
        },
        {
            "kind": "redefined-command",
            "path": "mise.toml",
            "message": "Replaces stan's test command",
            "fix": "Move it to test under [commands] in stan.toml",
        },
        {
            "kind": "other-tool-version",
            "path": "mise.toml",
            "message": "Uses ruff 0.17.7 instead of 0.17.8",
            "fix": "Delete it there; stan's rules are tested with its own version",
        },
    ]);
    assert_eq!(problems(&repo), expected);
}

#[test]
fn a_tool_under_a_longer_name_is_reported() {
    let repo = applied();
    repo.write("mise.toml", "[tools]\n\"aqua:astral-sh/ruff\" = \"0.17.7\"\n");
    let expected = json!([{
        "kind": "other-tool-version",
        "path": "mise.toml",
        "message": "Uses aqua:astral-sh/ruff 0.17.7 instead of 0.17.8",
        "fix": "Delete it there; stan's rules are tested with its own version",
    }]);
    assert_eq!(problems(&repo), expected);
}

#[test]
fn tools_that_mise_leaves_out_are_reported() {
    let repo = applied();
    repo.write("mise.toml", "[settings]\ndisable_tools = [\"ruff\", \"ty\"]\n");
    assert_eq!(repo.mise(&["trust"]).code, Some(0));
    let expected = json!([{
        "kind": "left-out",
        "path": MISE,
        "message": "mise leaves out ruff, ty from this file",
        "fix": "Look for the setting that does this, such as disable_tools in mise.toml, and delete it",
    }]);
    assert_eq!(problems(&repo), expected);
}

/// Without the file, mise knows none of its tools and commands. One problem says that.
#[test]
fn a_missing_mise_file_is_one_problem() {
    let repo = applied();
    repo.remove(MISE);
    let expected = json!([{
        "kind": "missing",
        "path": MISE,
        "message": "Missing",
        "fix": "Run stan apply",
    }]);
    assert_eq!(problems(&repo), expected);
}

#[test]
fn a_repo_may_have_its_own_commands_and_tools() {
    let repo = applied();
    let own = "[tools]\nnode = \"24.1.0\"\n\n[tasks]\ndeploy = \"make deploy\"\n";
    repo.write("mise.toml", own);
    assert_eq!(problems(&repo), json!([]));
}

/// Trusting the file would let the repo run code, so stan leaves that to the user.
#[test]
fn mise_settings_that_are_not_trusted_stop_the_check() {
    let repo = applied();
    repo.write("mise.toml", "[env]\nSTAMP = \"{{ exec(command='touch ran') }}\"\n");
    for _ in 0..2 {
        let run = repo.stan(&["check"]);
        assert!(run.err.starts_with("stan: mise failed: "), "{}", run.err);
        assert!(run.err.contains("mise trust"), "{}", run.err);
        assert_eq!(run.out, "");
        assert_eq!(run.code, Some(2));
        assert!(!repo.has("ran"));
    }
}

#[test]
fn a_repo_without_a_config_is_refused() {
    let run = Repo::new(&[]).stan(&["check"]);
    assert_eq!(run.err, "stan: this repo has no stan.toml; stan init makes one\n");
    assert_eq!(run.code, Some(2));
}

/// A repo that `stan apply` has set up.
fn applied() -> Repo {
    set_up(&[("stan.toml", CONFIG)])
}

fn set_up(files: &[(&str, &str)]) -> Repo {
    let repo = Repo::new(files);
    let run = repo.stan(&["apply", "--yes"]);
    assert_eq!(run.err, "");
    assert!(repo.has(MISE));
    repo
}

/// What `stan check --json` finds, after checking that the exit code agrees.
#[track_caller]
fn problems(repo: &Repo) -> Value {
    let run = repo.stan(&["check", "--json"]);
    assert_eq!(run.err, "");
    let mut result: Value = serde_json::from_str(&run.out).expect("the output is JSON");
    let problems = result["problems"].take();
    let is_clean = problems.as_array().expect("the problems are a list").is_empty();
    assert_eq!(run.code, Some(i32::from(!is_clean)));
    problems
}
