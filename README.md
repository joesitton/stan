# 📏 stan

**One `stan.toml`, the same standards in every repo:** linters, git hooks and CI.

stan writes the config files for the tools below, then checks that nobody changed or
bypassed them.

## Languages

| Language | Checked with |
| --- | --- |
| Python | Ruff, ty, complexipy |
| TypeScript | Biome, tsc |
| Go | golangci-lint |
| Rust | Clippy, rustfmt |

Each one also gets [conga](https://github.com/joesitton/conga) for declaration order, and
ast-grep for stan's own rules.

## Install

You need Rust 1.100 or newer, and [mise](https://mise.jdx.dev), which installs the other tools.

```sh
cargo install --locked --git https://github.com/joesitton/stan
```

## Use

```sh
stan init       # write a stan.toml, after a few questions
stan apply      # write the config files, after showing them
mise run setup  # install the git hooks
```

From then on, these work for everyone who has mise. It installs stan too:

```sh
mise run format
mise run lint
mise run typecheck
mise run test
```

And stan keeps the repo in line:

```sh
stan check               # report drift, and ways around the rules
stan explain pathlib     # show a rule, with its reason and examples
stan review --base main  # list the rules that only a reviewer can judge
```

Without stan installed, put `mise run` in front, as in `mise run stan explain pathlib`.

Add `--json` for scripts. `stan check` exits 0 when all is in line, 1 when it finds
something, and 2 on errors.

## Configure

After a change to `stan.toml`, run `stan apply` again.

```toml
version = "0.1.0"
preset = "base"
languages = ["python"]
features = ["hooks", "ci", "agents", "secrets", "dependencies"]
addons = ["docs"]
exclude = ["src/gen/**"]

[python]
version = "3.14"
source = ["src", "tests"]

[[exception]]
rule = "python/pathlib"
paths = ["scripts/legacy/**"]
reason = "Runs on a host whose tooling passes string paths."
```

`stan init --help` says what each feature and add-on does.

`[commands]` holds checks of the repo's own. In a TypeScript repo, `stan init` fills it from the
`lint` and `test` scripts in `package.json`, unless a script only does what stan does anyway. It
leaves out `test` when the repo has other languages too, because `test` replaces the test
commands of all of them.

```toml
[commands]
lint_extra = ["bun install --frozen-lockfile", "bun run lint"]    # after stan's own lint
test = "bun install --frozen-lockfile && bun run test"            # instead of stan's tests
```

To release a Rust program on GitHub, add `releases` to the features and name the program:

```toml
[releases]
binary = "notes"
```

## Add your own rules

Put a Markdown file in `.stan`, in the folder of a language, `shared` or `github`. This is
`.stan/python/no-print.md`:

````markdown
+++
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
````

Then run `stan apply`. Lint, `stan explain` and `[[exception]]` treat it like stan's own rules,
and `stan test` checks that it reports the bad example and not the good one.

| Tool | Finds | Needs |
| --- | --- | --- |
| [ast-grep](https://ast-grep.github.io/reference/rule.html) | code of a certain shape | `rule`, `fix` |
| `git-grep` | text that matches an extended regular expression | `regex`, `fix` |
| `reviewer` | nothing by itself: `stan review` asks its question | `question` |

Rules in `shared` name a `language` for ast-grep, and rules in `github` can't use it.
A rule about JSX needs globs that end in `.tsx`, and no others.

## Develop

```sh
mise run setup  # install the git hooks
mise run lint && mise run typecheck && mise run test
```

Each rule is a file in [rules](rules), and the examples in it are its tests.

Start pull request titles with a type, such as `feat:` or `fix:`.

## License

[MIT](LICENSE)
