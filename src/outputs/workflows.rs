//! `.github/workflows/stan.yml` and `stan-pr-title.yml`: the checks that GitHub runs.

use crate::config::{Config, Feature};
use crate::files::{MARK, Output};
use crate::outputs::{betterleaks, block, committed, mise};
use crate::rules::Rule;

const CHECKOUT: &str = "actions/checkout@3d3c42e5aac5ba805825da76410c181273ba90b1 # v7.0.1";
const SETUP: &str = "jdx/mise-action@409a78585f16b1cb5a75497118d8054c35839b01 # v5.6.2";
/// The version of mise that stan is tested with.
const MISE: &str = "2026.12.16";

const CHECK: &str = r"# MARK
name: stan

on:
  pull_request:
  push:
    branches: [main, master]

permissions:
  contents: read

# A new push to a pull request replaces the run before it. On the main branch each push gets its own run, because GitHub
# would drop one that is still waiting, and nothing would search its commits for secrets.
concurrency:
  group: ${{ github.workflow }}-${{ github.event.pull_request.number || github.run_id }}
  cancel-in-progress: true

jobs:
  check:
    name: Check (${{ matrix.os }})
    runs-on: ${{ matrix.os }}
    timeout-minutes: 15
    strategy:
      fail-fast: false
      matrix:
        os: [SYSTEMS]
    steps:
      - uses: CHECKOUT
        with:
          persist-credentials: false
      - uses: SETUP
        with:
          version: MISE_VERSION
      - run: DRIFT
      - run: mise run lint
      - run: mise run typecheck
      - run: mise run test
";

const SECRETS: &str = r"
  secrets:
    name: Secrets
    runs-on: ubuntu-latest
    timeout-minutes: 5
    steps:
      - uses: CHECKOUT
        with:
          fetch-depth: 0
          persist-credentials: false
      - uses: SETUP
        with:
          version: MISE_VERSION
          install_args: betterleaks
      - name: Look for secrets in the new commits
        env:
          BEFORE: ${{ github.event.pull_request.base.sha || github.event.before }}
        run: |
";

/// For the step that installs stan. Jobs behind the same address share a small number of requests without a token, and
/// mise's action keeps its own to itself. Later steps run the repo's code, and stan is there by then.
const TOKEN: &str = "
        env:
          MISE_GITHUB_TOKEN: ${{ github.token }}";

/// GitHub has no commit to start from for a new branch, and after a forced push it can be gone.
const RANGE: &str = r#"range=HEAD
if git cat-file -e "$BEFORE^{commit}" 2> /dev/null; then range="$BEFORE..HEAD"; fi
"#;

const TITLE: &str = r#"# MARK
name: stan PR title

on:
  pull_request:
    types: [opened, edited, reopened, synchronize]

permissions:
  contents: read

concurrency:
  group: ${{ github.workflow }}-${{ github.ref }}
  cancel-in-progress: true

jobs:
  title:
    name: PR title
    runs-on: ubuntu-latest
    timeout-minutes: 5
    steps:
      - uses: CHECKOUT
        with:
          persist-credentials: false
      - uses: SETUP
        with:
          version: MISE_VERSION
          install_args: committed
      # A squash merge makes the title the subject of its commit. `stan check --github` reports it when GitHub is set up
      # to use something else.
      - name: Check the title
        env:
          AUTHOR: ${{ github.event.pull_request.user.login }}
          TITLE: ${{ github.event.pull_request.title }}
        run: |
          if test "$AUTHOR" = "dependabot[bot]"; then
            echo "Dependabot writes its own titles, and some are too long."
            exit 0
          fi
          printf '%s\n' "$TITLE" | mise exec committed -- committed --commit-file -
"#;

pub fn outputs(config: &Config, rules: &[&Rule]) -> [Output; 2] {
    let is_on = config.has(Feature::Ci);
    let has_title = is_on && committed::rule(rules).is_some();
    [
        Output::File {
            path: ".github/workflows/stan.yml".to_owned(),
            text: is_on.then(|| check(config, rules)),
        },
        Output::File {
            path: ".github/workflows/stan-pr-title.yml".to_owned(),
            text: has_title.then(|| filled(TITLE)),
        },
    ]
}

/// A template with the versions that every workflow of stan's uses.
pub fn filled(template: &str) -> String {
    let values = [
        ("MARK", MARK),
        ("CHECKOUT", CHECKOUT),
        ("SETUP", SETUP),
        ("MISE_VERSION", MISE),
    ];
    let mut text = template.to_owned();
    for (name, value) in values {
        text = text.replace(name, value);
    }
    text
}

fn check(config: &Config, rules: &[&Rule]) -> String {
    let macos = if config.ci.macos { ", macos-latest" } else { "" };
    let token = if config.own_build.stan.is_none() { TOKEN } else { "" };
    let check = filled(CHECK)
        .replace("SYSTEMS", &format!("ubuntu-latest{macos}"))
        .replace("DRIFT", &format!("{} check{token}", mise::stan(config)));
    // remerge shows what someone added while merging, without the commits that the merge brings in.
    let git = "git log --patch --diff-merges=remerge \"$range\"";
    let script = betterleaks::script(config, rules, git);
    let secrets = script.map(|script| filled(SECRETS) + &block(&(RANGE.to_owned() + &script), 10));
    check + &secrets.unwrap_or_default()
}
