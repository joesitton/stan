//! Releases of a Rust program. Release Please keeps a pull request open for the next version, and GitHub builds the
//! archives once someone merges it.

use std::path::Path;

use serde_json::json;
use toml::Spanned;

use crate::config::Repo;
use crate::files::{MARK, Output};
use crate::outputs::{json, workflows};
use crate::shell::quoted;
use crate::{cargo, git};

/// Where the archives go.
pub const FOLDER: &str = "dist/";

const VERSIONS: &str = ".release-please-manifest.json";

/// JSON has no comments, and Release Please only allows this key for a package. The first line has to hold it, because
/// that is where stan looks for its mark.
const SETTINGS: &str = r#"{ "packages": { ".": { "$comment": "MARK" } },
  "$schema": "https://raw.githubusercontent.com/googleapis/release-please/main/schemas/config.json",
  "release-type": "rust",EXTRA
  "include-component-in-tag": false,
  "bump-minor-pre-major": true,
  "draft": true,
  "force-tag-creation": true,
  "pull-request-header": " ",
  "pull-request-footer": " ",
  "pull-request-title-pattern": "chore: release${component} v${version}",
  "changelog-sections": [
    { "type": "feat", "section": "Features" },
    { "type": "fix", "section": "Bug Fixes" },
    { "type": "perf", "section": "Performance Improvements" },
    { "type": "revert", "section": "Reverts" },
    { "type": "refactor", "section": "Code Refactoring" },
    { "type": "deps", "section": "Dependencies" },
    { "type": "chore", "section": "Miscellaneous Chores", "hidden": true },
    { "type": "docs", "section": "Documentation", "hidden": true },
    { "type": "test", "section": "Tests", "hidden": true },
    { "type": "build", "section": "Build System", "hidden": true },
    { "type": "ci", "section": "Continuous Integration", "hidden": true }
  ]
}
"#;

const OWN_VERSION: &str = r#"
  "extra-files": [{ "type": "toml", "path": "stan.toml", "jsonpath": "$.version" }],"#;

const WORKFLOW: &str = r#"# MARK
name: stan release

on:
  push:
    branches: [main, master]

permissions: {}

# Runs that overlap could update the release pull request from old versions.
concurrency:
  group: ${{ github.workflow }}
  cancel-in-progress: false

jobs:
  # Keeps a release pull request up to date. Merging that one creates the tag and a draft release. `stan check --github`
  # reports it when GitHub doesn't let a workflow open pull requests.
  release-please:
    name: Release Please
    runs-on: ubuntu-latest
    timeout-minutes: 10
    permissions:
      contents: write
      issues: write
      pull-requests: write
    outputs:
      release_created: ${{ steps.release.outputs.release_created }}
      tag_name: ${{ steps.release.outputs.tag_name }}
    steps:
      - uses: googleapis/release-please-action@27f1e904f8f8f51ba798e71484ab92895a74d0dc # v5.0.4
        id: release

  # In this workflow, because a tag created with the workflow's own token starts no other workflow.
  build:
    name: Build (${{ matrix.target }})
    needs: release-please
    # Release Please can still fail after it created the release, and a rerun would not find that release again.
    if: ${{ !cancelled() && needs.release-please.outputs.release_created == 'true' }}
    runs-on: ${{ matrix.os }}
    timeout-minutes: 20
    permissions:
      attestations: write
      contents: write
      id-token: write
    strategy:
      fail-fast: false
      matrix:
        # Each target builds on its own kind of machine, so the program can also run there.
        include:
          - { target: x86_64-unknown-linux-musl, os: ubuntu-24.04 }
          - { target: aarch64-unknown-linux-musl, os: ubuntu-24.04-arm }
          - { target: x86_64-apple-darwin, os: macos-26-intel }
          - { target: aarch64-apple-darwin, os: macos-26 }
    env:
      TAG: ${{ needs.release-please.outputs.tag_name }}
      TARGET: ${{ matrix.target }}
      # Without this, mise would install every tool of the repo before it runs the command.
      MISE_TASK_RUN_AUTO_INSTALL: "false"
    steps:
      - uses: CHECKOUT
        with:
          ref: ${{ needs.release-please.outputs.tag_name }}
          persist-credentials: false

      - uses: SETUP
        with:
          version: MISE_VERSION
          install: false
          cache: false

      # The repo's rust-toolchain.toml says which version.
      - name: Install Rust
        run: rustup toolchain install && rustup target add "$TARGET"

      - name: Install the C compiler for static programs
        if: ${{ runner.os == 'Linux' }}
        run: sudo apt-get update && sudo apt-get install --yes musl-tools

      - run: mise run package

      # Cargo knows the version of every program, also of one that can't print its own.
      - name: Check the version
        run: |
          id=$(cargo pkgid --locked)
          test "${id##*[#@]}" = "${TAG#v}"

      # In a private repo, GitHub only allows this on its Enterprise Cloud plan.
      - uses: actions/attest@1e69f48acb82d1966a394da916b4c1698aa569d6 # v4.2.2
        if: ${{ !github.event.repository.private }}
        with:
          subject-path: dist/*.tar.gz

      - name: Upload to the draft release
        run: gh release upload "$TAG" dist/* --clobber
        env:
          GH_TOKEN: ${{ github.token }}

  publish:
    name: Publish
    needs: [release-please, build]
    if: ${{ !cancelled() && needs.build.result == 'success' }}
    runs-on: ubuntu-latest
    timeout-minutes: 5
    permissions:
      contents: write
    steps:
      - run: gh release edit "$TAG" --draft=false
        env:
          GH_REPO: ${{ github.repository }}
          GH_TOKEN: ${{ github.token }}
          TAG: ${{ needs.release-please.outputs.tag_name }}
"#;

/// COPYFILE_DISABLE keeps macOS from adding files of its own to the archive.
const PACKAGE: &str = r#"target="${TARGET:-$(rustc -vV | sed -n 's/^host: //p')}"
name="$binary-$target.tar.gz"
cargo build --release --locked --target "$target" --bin "$binary"
mkdir -p dist
set --
for file in LICENSE*; do
  if test -f "$file"; then set -- "$@" "$file"; fi
done
COPYFILE_DISABLE=1 tar -czf "dist/$name" "$@" -C "target/$target/release" "$binary"
cd dist
shasum -a 256 "$name" > "$name.sha256"
"#;

pub fn outputs(repo: &Repo) -> Result<Vec<Output>, String> {
    let binary = repo.config.release().map(Spanned::get_ref);
    let file = |path: &str, text| Output::File {
        path: path.to_owned(),
        text,
    };
    // A release of stan makes the version in the repo's own stan.toml an old one, which stan check reports.
    let extra = repo.config.own_build.stan.as_ref().map_or("", |_| OWN_VERSION);
    let mut outputs = vec![
        file(
            ".github/workflows/stan-release.yml",
            binary.map(|_| workflows::filled(WORKFLOW)),
        ),
        file(
            "release-please-config.json",
            binary.map(|_| SETTINGS.replace("MARK", MARK).replace("EXTRA", extra)),
        ),
    ];
    // Release Please keeps the version in here up to date, so stan only writes the file when there is none.
    if let Some(binary) = binary.filter(|_| !repo.root.join(VERSIONS).exists()) {
        let versions = json(&json!({ ".": first_version(&repo.root, binary)? }));
        outputs.push(file(VERSIONS, Some(versions + "\n")));
    }
    Ok(outputs)
}

/// A script that builds the program for $TARGET, or else for this machine, and puts it in an archive with its license.
pub fn package(binary: &str) -> String {
    format!("set -e\nbinary={}\n{PACKAGE}", quoted(binary))
}

/// The version that counts as released. After 0.0.0, Release Please proposes 0.1.0, whatever Cargo.toml says. After any
/// other version it proposes the next one, which would skip the 0.1.0 of a repo that never released it.
fn first_version(root: &Path, binary: &str) -> Result<String, String> {
    let version = cargo::package(root, "version")?;
    let number = version.split(['-', '+']).next().unwrap_or_default();
    let is_early = number == "0.1.0" || number.starts_with("0.0.");
    // The forms that a release of this program can have. Any other tag can be a date, or the release of something else.
    let program = format!("{binary}-v0.[0-9]*");
    let package = format!("{}-v0.[0-9]*", cargo::package(root, "name")?);
    if is_early && !git::has_tag(root, &["v0.[0-9]*", "0.[0-9]*", &program, &package])? {
        return Ok("0.0.0".to_owned());
    }
    Ok(version)
}
