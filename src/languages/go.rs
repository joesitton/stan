//! Go: golangci-lint lints and formats, and the go command builds and tests. go.mod says which Go version a repo needs,
//! and the go command fetches a newer one by itself.

use crate::config::Config;
use crate::languages::Toolchain;
use crate::outputs::golangci;
use crate::rules::Rule;
use crate::shell::{pathspecs, skipped_files};
use crate::values::BuildTag;

pub fn toolchain(config: &Config, rules: &[&Rule]) -> Toolchain {
    let tags: Vec<&str> = config.go.tags.iter().map(BuildTag::as_str).collect();
    let tags = match tags[..] {
        [] => String::new(),
        _ => format!(" -tags {}", tags.join(",")),
    };
    let mut toolchain = Toolchain {
        conga: "go",
        conga_skips: &[],
        tools: vec![("go", "1.27.5"), ("golangci-lint", "2.16.0")],
        ignored: &["*.test", "*.out"],
        other_configs: vec![golangci::OTHER_CONFIGS],
        format: Vec::new(),
        lint: vec![("golangci-lint", "golangci-lint run".to_owned())],
        test: vec![format!("go test{tags} ./...")],
        // Without -o, a repo with a single program would get its binary in the root.
        typecheck: vec![format!("go build{tags} -o /dev/null ./..."), all_files(config, &tags)],
    };
    if golangci::is_formatting(rules) {
        // golangci-lint run --fix can leave out an import that its fix needs, so this only formats.
        toolchain.format.push("golangci-lint fmt".to_owned());
        // The linters skip files with a build tag or for another system, and this one doesn't.
        let check = "golangci-lint fmt --diff".to_owned();
        toolchain.lint.push(("golangci-format", check));
    }
    toolchain
}

/// Go skips a folder that go.mod ignores, that starts with a dot or _, or whose files all ask for other build tags. It
/// lists a file for another system with the ones that ask for a tag, so in any other folder both count as read.
fn all_files(config: &Config, tags: &str) -> String {
    // Go wants {{ and }} here, but mise would read those as a template of its own. The shell puts them together.
    let files = r#"'{''{range .%s}''}{''{$.Dir}''}/{''{.}''}{''{"\\n"}''}{''{end}''}'"#;
    let kinds = "GoFiles CgoFiles IgnoredGoFiles TestGoFiles XTestGoFiles";
    let list = format!("go list -e{tags} -f \"$(printf {files} {kinds})\" ./...");
    // Go also skips a folder with nothing for the system it runs on, so the result would depend on the machine.
    let each_system = "for system in darwin linux windows; do for processor in amd64 arm64; do";
    let read = format!("{each_system} GOOS=$system GOARCH=$processor {list}; done; done");
    let fix = "Go skips these files. Move them to a folder that it reads, or name their build tag in tags under [go] in stan.toml. Code that nobody builds goes in exclude there.";
    skipped_files(&pathspecs(["**/*.go"], &config.exclude), &read, fix)
}
