# 📏 stan

**One `stan.toml`, the same standards in every repo:** linters, git hooks, CI and a style guide.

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

From then on, these work for everyone, also without stan:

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

`stan init --help` says what each feature and add-on does. To release a Rust program on
GitHub, add `releases` to the features and name the program:

```toml
[releases]
binary = "notes"
```

## Develop

```sh
mise run setup  # install the git hooks
mise run lint && mise run typecheck && mise run test
```

Each rule is a file in [rules](rules), and the examples in it are its tests.

Start pull request titles with a type, such as `feat:` or `fix:`.

## License

[MIT](LICENSE)
