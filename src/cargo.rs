//! What a repo's own Cargo files say: which programs it builds, and what keeps Clippy quiet.

use std::path::{Component, Path, PathBuf};

use toml::{Table, Value};

use crate::files;

pub const MANIFEST: &str = "Cargo.toml";

/// Where Cargo looks for settings in the folder it runs in, which is the root.
const CONFIGS: [&str; 2] = [".cargo/config", ".cargo/config.toml"];

/// Whether the package in the root has a program with this name.
pub fn builds(root: &Path, program: &str) -> Result<bool, String> {
    let manifest = read(root, MANIFEST)?;
    let is_named = |table: &Value| table.get("name").and_then(Value::as_str) == Some(program);
    let programs = manifest.get("bin").and_then(Value::as_array);
    let programs = programs.map(Vec::as_slice).unwrap_or_default();
    let is_listed = programs.iter().any(is_named);
    let paths = programs.iter().filter_map(|table| table.get("path")?.as_str());
    let listed: Vec<PathBuf> = paths.map(|path| root.join(path)).collect();
    // Cargo also finds programs by itself, but not in a file that is listed under another name. The one in src/main.rs has
    // the name of the package.
    let has = |path: &str| {
        let path = root.join(path);
        path.is_file() && !listed.contains(&path)
    };
    let is_main = has("src/main.rs") && manifest.get("package").is_some_and(is_named);
    let is_found = has(&format!("src/bin/{program}.rs")) || has(&format!("src/bin/{program}/main.rs"));
    Ok(is_listed || is_main || is_found)
}

/// The name or the version of the package in the root.
pub fn package(root: &Path, key: &str) -> Result<String, String> {
    let manifest = read(root, MANIFEST)?;
    let value = manifest.get("package").and_then(|package| package.get(key));
    let value = value.and_then(Value::as_str).map(str::to_owned);
    value.ok_or_else(|| format!("{MANIFEST}: releases needs a {key} under [package]"))
}

/// The lints that a Cargo.toml turns off, which -D warnings doesn't turn back on.
pub fn allowed_lints(root: &Path, path: &str) -> Result<Vec<String>, String> {
    let manifest = read(root, path)?;
    let workspace = manifest.get("workspace").and_then(|workspace| workspace.get("lints"));
    let mut allowed = Vec::new();
    for tools in [manifest.get("lints"), workspace].into_iter().flatten() {
        for (tool, lints) in tools.as_table().into_iter().flatten() {
            for (lint, level) in lints.as_table().into_iter().flatten() {
                if level.get("level").unwrap_or(level).as_str() != Some("allow") {
                    continue;
                }
                // Only the lints of other tools have a prefix.
                let prefix = if tool == "rust" {
                    String::new()
                } else {
                    format!("{tool}::")
                };
                allowed.push(prefix + lint);
            }
        }
    }
    Ok(allowed)
}

/// The settings in the repo's Cargo configs with which Clippy passes on any code, each after the path of its file.
pub fn silencing_settings(root: &Path) -> Result<Vec<(String, String)>, String> {
    let mut paths = CONFIGS.map(str::to_owned).to_vec();
    let mut found = Vec::new();
    let mut next = 0;
    while let Some(path) = paths.get(next).cloned() {
        next += 1;
        let config = read(root, &path)?;
        for included in includes(&config) {
            let included = beside(&path, included);
            // Two files can include each other.
            if !paths.contains(&included) {
                paths.push(included);
            }
        }
        let settings = silencing_settings_in(&config).into_iter();
        found.extend(settings.map(|setting| (path.clone(), setting)));
    }
    Ok(found)
}

/// Whether an environment variable gives the compiler flags that turn off a lint, or all of them.
pub fn is_silencing_variable(name: &str, value: &str) -> bool {
    // CARGO_ENCODED_RUSTFLAGS has this character between its flags.
    let is_between = |c: char| c.is_whitespace() || c == '\u{1f}';
    name.ends_with("RUSTFLAGS") && are_silencing(value.split(is_between))
}

/// A file's settings, which are empty when there is no such file.
fn read(root: &Path, path: &str) -> Result<Table, String> {
    let text = files::read(root, path).map_err(|error| format!("{path}: {error}"))?;
    let table = text.unwrap_or_default().parse();
    table.map_err(|error: toml::de::Error| format!("{path}: {}", error.to_string().trim_end()))
}

/// The files that Cargo reads as a part of this config.
fn includes(config: &Table) -> impl Iterator<Item = &str> {
    let files = config.get("include").and_then(Value::as_array);
    let files = files.into_iter().flatten();
    files.filter_map(|file| file.get("path").unwrap_or(file).as_str())
}

/// The path of an included file, which starts from the folder of the config that names it.
fn beside(config: &str, included: &str) -> String {
    let folder = Path::new(config).parent().into_iter().flat_map(Path::components);
    let mut path = PathBuf::new();
    for part in folder.chain(Path::new(included).components()) {
        match part {
            Component::CurDir => {}
            Component::ParentDir if path.file_name().is_some() => {
                path.pop();
            }
            _ => path.push(part),
        }
    }
    path.display().to_string()
}

fn silencing_settings_in(config: &Table) -> Vec<String> {
    let table = |name: &str| config.get(name).and_then(Value::as_table);
    let mut settings = Vec::new();
    if table("build").is_some_and(silences) {
        settings.push("build.rustflags".to_owned());
    }
    for (target, options) in table("target").into_iter().flatten() {
        if options.as_table().is_some_and(silences) {
            settings.push(format!("target.{target}.rustflags"));
        }
    }
    let variables = table("env").into_iter().flat_map(Table::keys);
    let own = variables.filter(|name| name.starts_with("CLIPPY_"));
    settings.extend(own.map(|name| format!("env.{name}")));
    settings
}

/// Whether the rustflags in a table turn off a lint, or all of them.
fn silences(options: &Table) -> bool {
    match options.get("rustflags") {
        Some(Value::Array(flags)) => are_silencing(flags.iter().filter_map(Value::as_str)),
        Some(Value::String(flags)) => are_silencing(flags.split_whitespace()),
        _ => false,
    }
}

fn are_silencing<'a>(mut flags: impl Iterator<Item = &'a str>) -> bool {
    let silencing = ["-A", "--allow", "--cap-lints"];
    flags.any(|flag| silencing.iter().any(|start| flag.starts_with(start)))
}
