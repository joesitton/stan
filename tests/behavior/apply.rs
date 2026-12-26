//! `stan apply`: what it writes, what it leaves alone, and when it asks.

use std::fs::{self, Permissions};
use std::os::unix::fs::PermissionsExt;

use serde_json::{Value, json};
use stan::rules::{self, Rule};

use crate::support::{Repo, Run, VERSION, press};

const CONFIG: &str = concat!(
    "version = \"",
    env!("CARGO_PKG_VERSION"),
    r#""
preset = "base"
languages = ["python"]

[python]
version = "3.14"
source = ["src", "tests"]
"#
);

const TYPESCRIPT: &str = concat!(
    "version = \"",
    env!("CARGO_PKG_VERSION"),
    r#""
preset = "base"
languages = ["typescript"]

[typescript]
runner = "bun"
"#
);

const RUFF: &str = "ruff.toml";
const MISE: &str = ".config/mise/conf.d/stan.toml";
const CONGA: &str = "conga.toml";
const CUSTOM_RULE: &str = ".stan/ast-grep/python/structured-concurrency.yml";

/// Every custom rule for a Python repo, in the order stan writes them.
const CUSTOM_RULES: [&str; 10] = [
    ".stan/ast-grep/python/asyncio-timeout.yml",
    ".stan/ast-grep/python/no-check-then-open.yml",
    ".stan/ast-grep/python/no-constant-properties.yml",
    ".stan/ast-grep/python/no-future-annotations.yml",
    ".stan/ast-grep/python/no-manual-slots.yml",
    ".stan/ast-grep/python/no-private-imports.yml",
    ".stan/ast-grep/python/no-type-escapes.yml",
    CUSTOM_RULE,
    ".stan/ast-grep/shared/no-pass-through-wrappers-python.yml",
    ".stan/ast-grep/shared/suppression-reason-python.yml",
];

/// The style guide for a Python repo.
const GUIDE: [&str; 2] = ["docs/style/python.md", "docs/style/shared.md"];

/// The custom rules, the style guide, and the settings of mise, git, conga, Ruff and ast-grep.
const FILES: usize = CUSTOM_RULES.len() + GUIDE.len() + 5;

/// A Ruff config from before the repo used stan.
const OWN_RUFF: &str = "line-length = 80\n";

/// A file that stan wrote, for this repo or another one.
const MANAGED: &str = "# Managed by stan. Change stan.toml instead.\n";

#[test]
fn a_first_run_writes_every_file_and_a_second_changes_nothing() {
    let repo = Repo::new(&[("stan.toml", CONFIG), (".gitignore", "*.log\n")]);
    let run = repo.stan(&["apply", "--yes"]);
    assert_eq!(run.err, "");
    assert_eq!(
        run.out,
        format!(
            "new

  .config/mise/conf.d/stan.toml  docs/style/
  .stan/ast-grep/                ruff.toml
  conga.toml                     sgconfig.yml

edit  one section in each

  .gitignore

Wrote {FILES} files.
"
        )
    );
    assert_eq!(run.code, Some(0));

    let read_all = || {
        let settings = [RUFF, MISE, CONGA, "sgconfig.yml", ".gitignore"];
        let paths = settings.into_iter().chain(CUSTOM_RULES).chain(GUIDE);
        paths.map(|path| repo.read(path)).collect::<Vec<_>>()
    };
    let before = read_all();
    let run = repo.stan(&["apply", "--yes"]);
    assert_eq!(run.out, "ok  Every file matches stan.toml.\n");
    assert_eq!(run.code, Some(0));
    assert_eq!(before, read_all());
}

#[test]
fn settings_reach_the_tools_that_need_them() {
    let config = format!(
        r#"exclude = ["src/gen/**"]
{CONFIG}
[commands]
lint_extra = ["bunx stylelint '**/*.css'"]
test = "make test"
"#
    );
    let repo = Repo::new(&[("stan.toml", &config)]);
    assert_applied(&repo.stan(&["apply", "--yes"]));
    assert_eq!(
        repo.read(RUFF),
        r#"# Managed by stan. Change stan.toml instead.
line-length = 120
target-version = "py314"
src = [
    "src",
    "tests",
]
extend-exclude = ["src/gen/**"]

[lint]
select = [
    "A",
    "ANN2",
    "ASYNC",
    "B0",
    "B904",
    "B905",
    "B911",
    "B912",
    "BLE001",
    "C4",
    "D100",
    "D104",
    "DTZ",
    "E4",
    "E70",
    "E71",
    "E72",
    "E73",
    "E742",
    "E743",
    "E9",
    "F",
    "FBT",
    "FURB",
    "G",
    "I",
    "LOG",
    "PERF",
    "PIE",
    "PLE",
    "PLW0603",
    "PLW1510",
    "PTH",
    "RET",
    "RSE",
    "RUF005",
    "RUF006",
    "RUF007",
    "RUF008",
    "RUF009",
    "RUF01",
    "RUF02",
    "RUF03",
    "RUF04",
    "RUF05",
    "RUF06",
    "RUF07",
    "RUF1",
    "RUF2",
    "S101",
    "S602",
    "S605",
    "SIM",
    "UP",
]

[lint.per-file-ignores]
"**/*_test.py" = [
    "D100",
    "D104",
]
"**/test/**" = [
    "D100",
    "D104",
]
"**/test_*.py" = [
    "D100",
    "D104",
]
"**/tests/**" = [
    "ANN2",
    "D100",
    "D104",
    "S101",
]

[lint.isort]
combine-as-imports = true
force-sort-within-sections = true

[format]
exclude = ["**/*.md"]
"#
    );
    assert_eq!(
        repo.read(CONGA),
        r#"# Managed by stan. Change stan.toml instead.
exclude = ["src/gen/**"]

[go]
rules = []

[javascript]
rules = []

[rust]
rules = []
"#
    );
    assert_eq!(
        repo.read(MISE),
        r#"# Managed by stan. Change stan.toml instead.
[tools]
ast-grep = "0.51.4"
"github:joesitton/conga" = "0.1.0"
"pipx:complexipy" = "9.0.0"
ruff = "0.17.8"
ty = "1.5.0"
uv = "0.14.0"

[tasks.format]
description = "Fix and format the code"
run = [
    "conga --fix . || test $? -eq 1",
    "ruff check --fix --exit-zero",
    "ruff format",
]

[tasks.lint]
description = "Run every lint check"
run = ["mise run --jobs 1 --continue-on-error --output keep-order lint:ruff ::: lint:ruff-format ::: lint:complexipy ::: lint:ast-grep ::: lint:conga ::: lint:git-grep-suppression-reason-python ::: lint:extra-1"]

[tasks."lint:ast-grep"]
hide = true
run = ["ast-grep scan --no-ignore hidden --globs '!.git' --error=no-suppress-all"]

[tasks."lint:complexipy"]
hide = true
run = ["""list=$(mktemp) && trap 'rm -f "$list"' EXIT && { git -c core.quotePath=false -c core.precomposeUnicode=false grep --untracked --no-recurse-submodules --no-color -lz -e '' -- ':(glob)**/*.py' ':(exclude,glob)src/gen/**' > "$list" || test $? -eq 1; } && xargs -0 -r complexipy --isolated --snapshot-ignore --no-ignore --failed --plain --max-complexity-allowed 15 < "$list""""]

[tasks."lint:conga"]
hide = true
run = ["conga ."]

[tasks."lint:extra-1"]
hide = true
run = ["bunx stylelint '**/*.css'"]

[tasks."lint:git-grep-suppression-reason-python"]
hide = true
run = ["if git grep --untracked -nE '#[^A-Za-z]*ast-grep-ignore.*suppression-reason' -- ':(glob)**/*.py' ':(glob)**/*.pyi' ':(exclude,glob)src/gen/**'; then echo 'This rule cannot be silenced. Give each comment a reason instead.'; exit 1; else test $? -eq 1; fi"]

[tasks."lint:ruff"]
hide = true
run = ["ruff check"]

[tasks."lint:ruff-format"]
hide = true
run = ["ruff format --check"]

[tasks.test]
description = "Run the tests"
run = ["make test"]

[tasks.typecheck]
description = "Check the types"
run = [
    "uv sync --locked",
    "ty check --error-on-warning --force-exclude --python-version 3.14 --exclude 'src/gen/**' 'src' 'tests'",
]
"#
    );
    assert_eq!(
        repo.read(CUSTOM_RULE),
        r#"# Managed by stan. Change stan.toml instead.
id: structured-concurrency
language: python
severity: error
message: "Start each call with create_task inside async with asyncio.TaskGroup()."
note: "docs/style/python.md#structured-concurrency"
files: ["**/*.py"]
ignores: ["src/gen/**"]
rule: {
    "pattern": "asyncio.gather($$$ARGS)"
  }
"#
    );
}

#[test]
fn an_exception_turns_off_only_its_own_rule() {
    let config = format!(
        r#"{CONFIG}
[[exception]]
rule = "python/likely-bugs"
paths = ["legacy/**"]
reason = "Old code that nobody changes."

[[exception]]
rule = "python/structured-concurrency"
paths = ["legacy/**"]
reason = "Old code that nobody changes."
"#
    );
    let repo = Repo::new(&[("stan.toml", &config)]);
    assert_applied(&repo.stan(&["apply", "--yes"]));
    let ruff = repo.read(RUFF);
    let (rules, ignores) = ruff.split_once("[lint.per-file-ignores]\n").expect("a path is ignored");
    assert!(rules.contains("\"B0\""), "{rules}");
    // B904 belongs to python/exception-chaining, which stays on.
    assert_eq!(
        ignores,
        r#""**/*_test.py" = [
    "D100",
    "D104",
]
"**/test/**" = [
    "D100",
    "D104",
]
"**/test_*.py" = [
    "D100",
    "D104",
]
"**/tests/**" = [
    "ANN2",
    "D100",
    "D104",
    "S101",
]
"legacy/**" = [
    "ASYNC",
    "B0",
    "B905",
    "B911",
    "B912",
    "PLE",
    "RUF005",
    "RUF006",
    "RUF007",
    "RUF008",
    "RUF009",
    "RUF01",
    "RUF02",
    "RUF03",
    "RUF04",
    "RUF05",
    "RUF06",
    "RUF07",
    "RUF1",
    "RUF2",
]

[lint.isort]
combine-as-imports = true
force-sort-within-sections = true

[format]
exclude = ["**/*.md"]
"#
    );
    assert!(repo.read(CUSTOM_RULE).contains("ignores: [\"legacy/**\"]\n"));
}

#[test]
fn a_rule_that_is_off_everywhere_leaves_the_configs() {
    let repo = Repo::new(&[("stan.toml", CONFIG)]);
    assert_applied(&repo.stan(&["apply", "--yes"]));
    let off = |rule: &str| format!("\n[[exception]]\nrule = \"{rule}\"\nreason = \"A prototype.\"\n");
    // Without the rules that need a tool besides Ruff, those tools have to go too.
    let rules = rules::load().unwrap();
    let needs_more = |rule: &&Rule| rule.enforce.iter().any(|part| part.tool() != "ruff");
    let exceptions: String = rules.iter().filter(needs_more).map(|rule| off(&rule.id)).collect();
    let exceptions = off("python/exception-chaining") + &exceptions;
    repo.write("stan.toml", &(CONFIG.to_owned() + &exceptions));

    let run = repo.stan(&["apply", "--yes"]);
    assert_eq!(
        run.out,
        format!(
            "update

  .config/mise/conf.d/stan.toml  ruff.toml
  docs/style/

delete  no longer needed

  .stan/ast-grep/                docs/style/
  conga.toml                     sgconfig.yml

Wrote {} files.
",
            FILES - 1
        )
    );
    assert!(!repo.read(RUFF).contains("B904"));
    assert!(!repo.has(CUSTOM_RULE));
    assert!(!repo.has(CONGA));
    assert_eq!(
        repo.read(MISE),
        r#"# Managed by stan. Change stan.toml instead.
[tools]
ruff = "0.17.8"
uv = "0.14.0"

[tasks.format]
description = "Fix and format the code"
run = ["ruff check --fix --exit-zero"]

[tasks.lint]
description = "Run every lint check"
run = ["mise run --jobs 1 --continue-on-error --output keep-order lint:ruff"]

[tasks."lint:ruff"]
hide = true
run = ["ruff check"]

[tasks.test]
description = "Run the tests"
run = ["uv run --locked pytest"]

[tasks.typecheck]
description = "Check the types"
run = []
"#
    );
}

#[test]
fn a_typescript_repo_gets_its_own_tools() {
    let repo = Repo::new(&[("stan.toml", TYPESCRIPT)]);
    let run = repo.stan(&["apply", "--yes"]);
    assert_applied(&run);
    assert_eq!(
        run.out,
        "new

  .config/mise/conf.d/stan.toml  conga.toml
  .gitignore                     docs/style/
  .stan/ast-grep/                sgconfig.yml
  biome.jsonc                    tsconfig.stan.json

Wrote 12 files.
"
    );
    assert_eq!(
        repo.read(MISE),
        r#"# Managed by stan. Change stan.toml instead.
[tools]
ast-grep = "0.51.4"
biome = "2.6.12"
bun = "1.5.0"
"github:joesitton/conga" = "0.1.0"

[tasks.format]
description = "Fix and format the code"
run = [
    "conga --fix . || test $? -eq 1",
    "biome check --write || biome check --write --linter-enabled=false",
]

[tasks.lint]
description = "Run every lint check"
run = ["mise run --jobs 1 --continue-on-error --output keep-order lint:biome ::: lint:ast-grep ::: lint:conga ::: lint:git-grep-suppression-reason-typescript"]

[tasks."lint:ast-grep"]
hide = true
run = ["ast-grep scan --no-ignore hidden --globs '!.git' --error=no-suppress-all"]

[tasks."lint:biome"]
hide = true
run = ["biome check --error-on-warnings --max-diagnostics=none"]

[tasks."lint:conga"]
hide = true
run = ["conga ."]

[tasks."lint:git-grep-suppression-reason-typescript"]
hide = true
run = ["if git grep --untracked -nE 'suppression-reason-(typescript|tsx)' -- ':(glob)**/*.ts' ':(glob)**/*.tsx' ':(glob)**/*.mts' ':(glob)**/*.cts'; then echo 'This rule cannot be silenced. Give each comment a reason instead.'; exit 1; else test $? -eq 1; fi"]

[tasks.test]
description = "Run the tests"
run = [
    "bun install --frozen-lockfile",
    "bun test",
]

[tasks.typecheck]
description = "Check the types"
run = [
    "bun install --frozen-lockfile",
    "bun x --no-install tsc --noEmit",
    '''list=$(mktemp) && trap 'rm -f "$list"' EXIT && { git -c core.quotePath=false -c core.precomposeUnicode=false grep --untracked --no-recurse-submodules --no-color -l -e '' -- ':(glob)**/*.ts' ':(glob)**/*.tsx' ':(glob)**/*.mts' ':(glob)**/*.cts' > "$list" || test $? -eq 1; } && cd -P . && root=$PWD && if bun x --no-install tsc --noEmit --listFilesOnly | while IFS= read -r file; do printf '%s\n' "${file#"$root/"}"; done | grep -vxFf - "$list"; then echo 'tsc skips these files. Name them in files in tsconfig.json, or cover them with include. Generated code goes in exclude in stan.toml.'; exit 1; fi''',
]
"#
    );
    // Python, Go and Rust files are not stan's to order here.
    let conga = repo.read(CONGA);
    assert!(conga.contains("[python]\nrules = []\n"), "{conga}");
    assert!(!conga.contains("[javascript]"), "{conga}");
}

#[test]
fn a_go_repo_gets_its_own_tools() {
    let config = &format!("version = \"{VERSION}\"\npreset = \"base\"\nlanguages = [\"go\"]\n");
    let repo = Repo::new(&[("stan.toml", config)]);
    let run = repo.stan(&["apply", "--yes"]);
    assert_applied(&run);
    assert_eq!(
        run.out,
        "new

  .config/mise/conf.d/stan.toml  conga.toml
  .gitignore                     docs/style/
  .golangci.yml                  sgconfig.yml
  .stan/ast-grep/

Wrote 9 files.
"
    );
    assert_eq!(
        repo.read(MISE),
        r#"# Managed by stan. Change stan.toml instead.
[tools]
ast-grep = "0.51.4"
"github:joesitton/conga" = "0.1.0"
go = "1.27.5"
golangci-lint = "2.16.0"

[tasks.format]
description = "Fix and format the code"
run = [
    "conga --fix . || test $? -eq 1",
    "golangci-lint fmt",
]

[tasks.lint]
description = "Run every lint check"
run = ["mise run --jobs 1 --continue-on-error --output keep-order lint:golangci-lint ::: lint:golangci-format ::: lint:ast-grep ::: lint:conga ::: lint:git-grep-suppression-reason-go"]

[tasks."lint:ast-grep"]
hide = true
run = ["ast-grep scan --no-ignore hidden --globs '!.git' --error=no-suppress-all"]

[tasks."lint:conga"]
hide = true
run = ["conga ."]

[tasks."lint:git-grep-suppression-reason-go"]
hide = true
run = ["if git grep --untracked -nE 'suppression-reason-go' -- ':(glob)**/*.go' ':(exclude,glob)vendor/**'; then echo 'This rule cannot be silenced. Give each comment a reason instead.'; exit 1; else test $? -eq 1; fi"]

[tasks."lint:golangci-format"]
hide = true
run = ["golangci-lint fmt --diff"]

[tasks."lint:golangci-lint"]
hide = true
run = ["golangci-lint run"]

[tasks.test]
description = "Run the tests"
run = ["go test ./..."]

[tasks.typecheck]
description = "Check the types"
run = [
    "go build -o /dev/null ./...",
    '''list=$(mktemp) && trap 'rm -f "$list"' EXIT && { git -c core.quotePath=false -c core.precomposeUnicode=false grep --untracked --no-recurse-submodules --no-color -l -e '' -- ':(glob)**/*.go' ':(exclude,glob)vendor/**' > "$list" || test $? -eq 1; } && cd -P . && root=$PWD && if for system in darwin linux windows; do for processor in amd64 arm64; do GOOS=$system GOARCH=$processor go list -e -f "$(printf '{''{range .%s}''}{''{$.Dir}''}/{''{.}''}{''{"\\n"}''}{''{end}''}' GoFiles CgoFiles IgnoredGoFiles TestGoFiles XTestGoFiles)" ./...; done; done | while IFS= read -r file; do printf '%s\n' "${file#"$root/"}"; done | grep -vxFf - "$list"; then echo 'Go skips these files. Move them to a folder that it reads, or name their build tag in tags under [go] in stan.toml. Code that nobody builds goes in exclude there.'; exit 1; fi''',
]
"#
    );
}

/// Cargo comes from the machine, because mise would ignore the repo's rust-toolchain.toml.
#[test]
fn a_rust_repo_gets_its_own_tools() {
    let config = &format!("version = \"{VERSION}\"\npreset = \"base\"\nlanguages = [\"rust\"]\n");
    let repo = Repo::new(&[("stan.toml", config)]);
    let run = repo.stan(&["apply", "--yes"]);
    assert_applied(&run);
    assert_eq!(
        run.out,
        "new

  .config/mise/conf.d/stan.toml  conga.toml
  .gitignore                     docs/style/
  .stan/ast-grep/                rustfmt.toml
  clippy.toml                    sgconfig.yml

Wrote 10 files.
"
    );
    let managed = |settings| format!("{MANAGED}{settings}\n");
    assert_eq!(repo.read("clippy.toml"), managed("cognitive-complexity-threshold = 15"));
    assert_eq!(repo.read("rustfmt.toml"), managed("max_width = 120"));
    let mise = repo.read(MISE);
    let tools = "[tools]\nast-grep = \"0.51.4\"\n\"github:joesitton/conga\" = \"0.1.0\"\n\n";
    assert!(mise.contains(tools), "{mise}");
    let format = "run = [\n    \"conga --fix . || test $? -eq 1\",\n    \"cargo-fmt fmt --all -- --config-path rustfmt.toml\",\n]\n";
    assert!(mise.contains(format), "{mise}");
    assert!(mise.contains("run = [\"cargo test --locked --workspace\"]\n"), "{mise}");
    let conga = repo.read(CONGA);
    assert!(!conga.contains("[rust]"), "{conga}");
}

/// The published program could disagree with the code that is being changed.
#[test]
fn the_repo_of_a_tool_can_use_its_own_build() {
    let own = "[own_build]\nconga = \"cargo run --quiet --\"\nstan = \"cargo run --bin stan --\"\n";
    let features = "features = [\"hooks\", \"ci\", \"releases\"]\n\n[releases]\nbinary = \"stan\"\n\n";
    let config = format!("version = \"{VERSION}\"\npreset = \"base\"\nlanguages = [\"rust\"]\n{features}{own}");
    let package = "[package]\nname = \"stan\"\nversion = \"0.3.0\"\n";
    let manifest = &format!("{package}\n[[bin]]\nname = \"conga\"\n\n[[bin]]\nname = \"stan\"\n");
    let repo = Repo::new(&[("stan.toml", &config), ("Cargo.toml", manifest)]);
    assert_applied(&repo.stan(&["apply", "--yes"]));
    let mise = repo.read(MISE);
    assert!(!mise.contains("joesitton/conga"), "{mise}");
    for command in [
        "\"cargo run --quiet -- --fix . || test $? -eq 1\"",
        "\"cargo run --quiet -- .\"",
    ] {
        assert!(mise.contains(command), "{mise}");
    }
    let hooks = repo.read("lefthook.yml");
    let drift = "    - name: drift\n      run: |\n        cargo run --bin stan -- check\n";
    assert!(hooks.contains(drift), "{hooks}");
    assert!(!hooks.contains("command -v stan"), "{hooks}");
    let ci = repo.read(".github/workflows/stan.yml");
    assert!(ci.contains("      - run: cargo run --bin stan -- check\n"), "{ci}");

    // A release raises the version in Cargo.toml, and stan check would then find an old one in stan.toml.
    let releases: Value = serde_json::from_str(&repo.read("release-please-config.json")).unwrap();
    let extra = json!([{ "type": "toml", "path": "stan.toml", "jsonpath": "$.version" }]);
    assert_eq!(releases["extra-files"], extra);
}

/// Without the rule, the repo's own tsconfig.json decides how strict tsc is.
#[test]
fn types_are_still_checked_without_the_strict_settings() {
    let off = "\n[[exception]]\nrule = \"typescript/strict-types\"\nreason = \"A prototype.\"\n";
    let repo = Repo::new(&[("stan.toml", TYPESCRIPT)]);
    assert_applied(&repo.stan(&["apply", "--yes"]));
    repo.write("stan.toml", &(TYPESCRIPT.to_owned() + off));
    repo.write("tsconfig.json", "{ \"compilerOptions\": { \"strict\": false } }\n");
    assert_applied(&repo.stan(&["apply", "--yes"]));
    assert!(!repo.has("tsconfig.stan.json"));
    let mise = repo.read(MISE);
    for command in ["tsc --noEmit\"", "tsc --noEmit --listFilesOnly"] {
        assert!(mise.contains(command), "{mise}");
    }
    assert_applied(&repo.stan(&["check"]));
}

#[test]
fn a_repo_with_two_languages_gets_the_tools_of_both() {
    let both = CONFIG.replace("[\"python\"]", "[\"python\", \"typescript\"]");
    let repo = Repo::new(&[("stan.toml", &(both + "\n[typescript]\nrunner = \"bun\"\n"))]);
    assert_applied(&repo.stan(&["apply", "--yes"]));
    for path in [RUFF, "biome.jsonc", "tsconfig.stan.json"] {
        assert!(repo.has(path), "{path}");
    }
    for path in CUSTOM_RULES {
        assert!(repo.has(path), "{path}");
    }
    // Both languages ignore dist/.
    let ignored = repo.read(".gitignore");
    assert_eq!(ignored.matches("\ndist/\n").count(), 1, "{ignored}");
    // Each part of a shared rule only looks at the files of its own language.
    let python = repo.read(".stan/ast-grep/shared/suppression-reason-python.yml");
    assert!(python.contains("files: [\"**/*.py\",\"**/*.pyi\"]\n"), "{python}");
}

/// Shared rules cover several languages. A repo only gets the parts for its own.
#[test]
fn a_repo_without_a_language_gets_no_language_tools() {
    let config = &format!("version = \"{VERSION}\"\npreset = \"base\"\nlanguages = []\n");
    let repo = Repo::new(&[("stan.toml", config)]);
    let run = repo.stan(&["apply", "--yes"]);
    assert_applied(&run);
    assert_eq!(
        run.out,
        "new

  .config/mise/conf.d/stan.toml  docs/style/
  .gitignore

Wrote 3 files.
"
    );
    let mise = repo.read(MISE);
    for tool in ["ast-grep", "conga", "git grep"] {
        assert!(!mise.contains(tool), "{mise}");
    }
}

/// TaskGroup and asyncio.timeout are new in Python 3.11, and annotations are lazy from 3.14.
#[test]
fn rules_that_need_a_newer_python_are_left_out() {
    let newer = |version: &str| {
        let repo = Repo::new(&[("stan.toml", &CONFIG.replace("3.14", version))]);
        assert_applied(&repo.stan(&["apply", "--yes"]));
        let missing = CUSTOM_RULES.into_iter().filter(|path| !repo.has(path));
        missing.collect::<Vec<_>>()
    };
    let future = ".stan/ast-grep/python/no-future-annotations.yml";
    assert_eq!(newer("3.10"), [CUSTOM_RULES[0], future, CUSTOM_RULE]);
    assert_eq!(newer("3.11"), [future]);
    assert!(newer("3.14").is_empty());
}

#[test]
fn text_around_the_gitignore_section_is_kept() {
    let repo = Repo::new(&[("stan.toml", CONFIG), (".gitignore", "*.log")]);
    assert_applied(&repo.stan(&["apply", "--yes"]));
    let first = repo.read(".gitignore");
    assert!(first.starts_with("*.log\n\n# stan:start"), "{first}");
    assert!(first.contains("\n__pycache__/\n"), "{first}");
    assert!(first.ends_with("\n# stan:end\n"), "{first}");

    // An edited section is written again, and what follows it stays.
    repo.write(".gitignore", &(first.replace("__pycache__/\n", "") + "\n*.tmp\n"));
    assert_applied(&repo.stan(&["apply", "--yes"]));
    assert_eq!(repo.read(".gitignore"), first + "\n*.tmp\n");
}

#[test]
fn a_gitignore_section_without_an_end_is_refused() {
    let repo = Repo::new(&[("stan.toml", CONFIG), (".gitignore", "# stan:start\n*.log\n")]);
    let run = repo.stan(&["apply", "--yes"]);
    assert_eq!(
        run.err,
        "stan: .gitignore: needs one '# stan:start' line with one '# stan:end' line below it\n"
    );
    assert_eq!(run.code, Some(2));
    assert!(!repo.has(RUFF));
}

#[test]
fn a_file_stan_did_not_write_is_only_replaced_by_name() {
    let repo = Repo::new(&[("stan.toml", CONFIG), (RUFF, OWN_RUFF)]);
    let run = repo.stan(&["apply", "--yes"]);
    assert_eq!(
        run.err,
        "stan: stan didn't write ruff.toml; to replace it, pass --replace ruff.toml\n"
    );
    assert_eq!(run.code, Some(2));
    assert_eq!(repo.read(RUFF), OWN_RUFF);
    assert!(!repo.has(MISE));

    let run = repo.stan(&["apply", "--yes", "--replace", RUFF]);
    let listed = "replace  stan didn't write this\n\n  ruff.toml\n";
    assert!(run.out.contains(listed), "{}", run.out);
    assert_applied(&run);
    assert!(repo.read(RUFF).starts_with("# Managed by stan."));
}

#[test]
fn nothing_is_written_through_a_symlink() {
    let shared = [
        ("../shared/ruff.toml", MANAGED),
        ("../shared/ignore", "*.log\n"),
        ("../shared/stan/ast-grep/python/other.yml", MANAGED),
        ("../shared/config/mise/conf.d/stan.toml", MANAGED),
        ("../shared/stan.toml", &CONFIG.replace(VERSION, "0.0.9")),
    ];
    let links = [
        (RUFF, "../shared/ruff.toml"),
        (RUFF, "../shared/missing.toml"),
        (".gitignore", "../shared/ignore"),
        (".stan", "../shared/stan"),
        (".config", "../shared/config"),
        ("stan.toml", "../shared/stan.toml"),
    ];
    for (link, target) in links {
        let repo = Repo::new(&shared);
        if link != "stan.toml" {
            repo.write("stan.toml", CONFIG);
        }
        repo.link(link, target);
        let run = repo.stan(&["apply", "--yes"]);
        let message = "stan doesn't write through symlinks; replace it with a real file or folder";
        assert_eq!(run.err, format!("stan: {link}: {message}\n"));
        assert_eq!(run.code, Some(2));
        for (path, text) in shared {
            assert_eq!(repo.read(path), text, "{path} through {link}");
        }
        assert!(!repo.has("../shared/missing.toml"));
        assert!(!repo.has("sgconfig.yml"));
    }
}

#[test]
fn files_in_the_stan_folder_that_are_not_stans_are_left_alone() {
    let other = "../shared/stan/old.yml";
    let repo = Repo::new(&[("stan.toml", CONFIG), (".stan/notes.txt", "Mine.\n"), (other, MANAGED)]);
    fs::write(repo.root().join(".stan/.DS_Store"), [0xff, 0xfe]).unwrap();
    repo.link(".stan/linked", "../../shared/stan");
    assert_applied(&repo.stan(&["apply", "--yes"]));
    assert_applied(&repo.stan(&["check"]));
    for path in [".stan/notes.txt", ".stan/.DS_Store", ".stan/linked", other] {
        assert!(repo.has(path), "{path}");
    }
}

#[test]
fn a_failed_write_says_how_far_it_got() {
    let repo = Repo::new(&[("stan.toml", CONFIG)]);
    let folder = repo.root().join(".stan");
    fs::create_dir(&folder).unwrap();
    fs::set_permissions(&folder, Permissions::from_mode(0o555)).unwrap();
    let run = repo.stan(&["apply", "--yes"]);
    assert_eq!(
        run.err,
        format!(
            "stan: {}: Permission denied (os error 13)\n\
             2 files were already written; run stan apply again to write the rest\n",
            CUSTOM_RULES[0]
        )
    );
    assert_eq!(run.code, Some(2));

    fs::set_permissions(&folder, Permissions::from_mode(0o755)).unwrap();
    assert_applied(&repo.stan(&["apply", "--yes"]));
    assert_applied(&repo.stan(&["check"]));
}

#[test]
fn files_get_the_usual_permissions_and_keep_their_own() {
    let repo = Repo::new(&[("stan.toml", CONFIG), (".gitignore", "*.log\n")]);
    let mode = |path: &str| {
        let metadata = fs::metadata(repo.root().join(path)).unwrap();
        metadata.permissions().mode() & 0o777
    };
    let own = Permissions::from_mode(0o600);
    fs::set_permissions(repo.root().join(".gitignore"), own).unwrap();
    assert_applied(&repo.stan(&["apply", "--yes"]));
    assert_eq!(mode(RUFF), mode("stan.toml"));
    assert_eq!(mode(".gitignore"), 0o600);
}

/// The tools aren't installed here, so stan's own parts fail. The repo's parts after them still have to run, and in
/// order: the second one needs what the first one makes.
#[test]
fn lint_runs_every_check_in_order_before_it_fails() {
    let extra = r#"
[commands]
lint_extra = ["sleep 1; touch made; echo one ran; exit 1", "test -e made && echo two ran"]
"#;
    let repo = Repo::new(&[("stan.toml", &(CONFIG.to_owned() + extra))]);
    assert_applied(&repo.stan(&["apply", "--yes"]));
    repo.write("mise.toml", "[settings]\ntask.run_auto_install = false\n");
    assert_eq!(repo.mise(&["trust"]).code, Some(0));
    let run = repo.mise(&["run", "lint"]);
    let (one, two) = ("[lint:extra-1] one ran\n", "[lint:extra-2] two ran\n");
    assert!(run.out.contains(one) && run.out.contains(two), "{}{}", run.out, run.err);
    assert_ne!(run.code, Some(0));
}

#[test]
fn replacing_a_file_stan_does_not_generate_is_an_error() {
    let repo = Repo::new(&[("stan.toml", CONFIG)]);
    let run = repo.stan(&["apply", "--yes", "--replace", "pyproject.toml"]);
    assert_eq!(
        run.err,
        "stan: --replace pyproject.toml: stan doesn't generate that file\n"
    );
    assert_eq!(run.code, Some(2));
    assert!(!repo.has(RUFF));
}

#[test]
fn nothing_is_written_without_a_terminal_or_yes() {
    let repo = Repo::new(&[("stan.toml", CONFIG)]);
    let run = repo.stan(&["apply"]);
    assert_eq!(
        run.err,
        "stan: there is no terminal to ask in, so nothing was written; pass --yes to write these files\n"
    );
    assert!(run.out.contains("ruff.toml"), "{}", run.out);
    assert_eq!(run.code, Some(2));
    assert!(!repo.has(RUFF));
}

#[test]
fn a_repo_without_a_usable_config_is_refused() {
    let repo = Repo::new(&[]);
    let run = repo.stan(&["apply", "--yes"]);
    assert_eq!(run.err, "stan: this repo has no stan.toml; stan init makes one\n");
    assert_eq!(run.code, Some(2));

    let (without_table, _) = CONFIG.split_once("\n[python]").unwrap();
    repo.write("stan.toml", without_table);
    let run = repo.stan(&["apply", "--yes"]);
    assert_eq!(run.err, "stan: stan.toml:3: python needs a [python] table\n");
    assert_eq!(run.code, Some(2));
}

#[test]
fn a_newer_stan_updates_the_version_and_an_older_one_stops() {
    let repo = Repo::new(&[("stan.toml", &CONFIG.replace(VERSION, "0.0.9"))]);
    assert_applied(&repo.stan(&["apply", "--yes"]));
    assert_eq!(repo.read("stan.toml"), CONFIG);

    repo.write("stan.toml", &CONFIG.replace(VERSION, "99.0.0"));
    let run = repo.stan(&["apply", "--yes"]);
    let message = format!("this repo uses stan 99.0.0, and this is the older {VERSION}; update stan");
    assert_eq!(run.err, format!("stan: stan.toml:1: {message}\n"));
    assert_eq!(run.code, Some(2));
}

#[test]
fn the_written_files_are_also_available_as_json() {
    let repo = Repo::new(&[("stan.toml", CONFIG), (".gitignore", "*.log\n"), (RUFF, OWN_RUFF)]);
    let run = repo.stan(&["apply", "--yes", "--replace", RUFF, "--json"]);
    assert_eq!(run.err, "");
    let result: Value = serde_json::from_str(&run.out).expect("the output is JSON");
    let mut files = vec![(MISE, "new"), (".gitignore", "edit")];
    files.extend(CUSTOM_RULES.map(|path| (path, "new")));
    files.push((CONGA, "new"));
    files.extend(GUIDE.map(|path| (path, "new")));
    files.extend([(RUFF, "replace"), ("sgconfig.yml", "new")]);
    let files = files
        .into_iter()
        .map(|(path, action)| json!({"path": path, "action": action}));
    assert_eq!(result, json!({"files": files.collect::<Vec<_>>()}));
    assert_eq!(run.code, Some(0));
}

#[test]
fn a_terminal_shows_the_diff_and_asks_before_replacing_and_writing() {
    let repo = Repo::new(&[("stan.toml", CONFIG), (RUFF, OWN_RUFF)]);
    let mut terminal = repo.terminal(&["apply"]);
    terminal.exp_string("Replace ruff.toml?").unwrap();
    // No is preselected, and Show the diff is below it.
    press(&mut terminal, "\u{1b}[B\r");
    terminal.exp_string("-line-length = 80").unwrap();
    terminal.exp_string("+line-length = 120").unwrap();
    terminal.exp_string("Replace ruff.toml?").unwrap();
    press(&mut terminal, "\u{1b}[A\r");
    terminal.exp_string(&format!("Write {FILES} files?")).unwrap();
    assert_eq!(repo.read(RUFF), OWN_RUFF);
    press(&mut terminal, "\u{1b}[A\r");
    terminal.exp_string(&format!("Wrote {FILES} files.")).unwrap();
    terminal.exp_eof().unwrap();
    assert!(repo.read(RUFF).starts_with("# Managed by stan."));
    assert!(repo.has(MISE));
}

#[test]
fn a_terminal_run_skips_a_file_you_keep() {
    let repo = Repo::new(&[("stan.toml", CONFIG), (RUFF, OWN_RUFF)]);
    let mut terminal = repo.terminal(&["apply"]);
    terminal.exp_string("Replace ruff.toml?").unwrap();
    press(&mut terminal, "\r");
    let others = FILES - 1;
    terminal.exp_string(&format!("Write {others} files?")).unwrap();
    press(&mut terminal, "\u{1b}[A\r");
    let wrote = format!("Wrote {others} files. Skipped ruff.toml");
    terminal.exp_string(&wrote).unwrap();
    terminal.exp_eof().unwrap();
    assert_eq!(repo.read(RUFF), OWN_RUFF);
    assert!(repo.has(MISE));
}

#[test]
fn a_terminal_run_writes_nothing_after_no_or_ctrl_c() {
    for answer in ["\r", "\u{3}"] {
        let repo = Repo::new(&[("stan.toml", CONFIG)]);
        let mut terminal = repo.terminal(&["apply"]);
        terminal.exp_string(&format!("Write {FILES} files?")).unwrap();
        press(&mut terminal, answer);
        terminal.exp_string("Nothing was written.").unwrap();
        terminal.exp_eof().unwrap();
        assert!(!repo.has(RUFF));
    }
}

#[track_caller]
fn assert_applied(run: &Run) {
    assert_eq!(run.err, "");
    assert_eq!(run.code, Some(0));
}
