//! Values in `stan.toml` that must have a certain form: versions, paths and globs.

use std::fmt;
use std::ops::RangeInclusive;
use std::path::Path;

use serde::Deserialize;

/// A stan version, such as 0.1.0.
#[derive(Clone, Copy, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd)]
#[serde(try_from = "String")]
pub struct Version([u64; 3]);

/// A Python version, such as 3.14.
#[derive(Clone, Copy, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd)]
#[serde(try_from = "String")]
pub struct PythonVersion {
    minor: u8,
}

/// A folder of the repo, or `.` for all of it.
#[derive(Debug, Deserialize)]
#[serde(try_from = "String")]
pub struct Folder(String);

/// A word that a Go file can ask for in its //go:build line.
#[derive(Debug, Deserialize)]
#[serde(try_from = "String")]
pub struct BuildTag(String);

/// A pattern for paths that Ruff, ty, ast-grep and git all read the same way. The other tools get it in a form of their
/// own.
#[derive(Clone, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd)]
#[serde(try_from = "String")]
pub struct Glob(String);

impl Version {
    /// The version of this program.
    pub fn current() -> Self {
        let version = env!("CARGO_PKG_VERSION").to_owned();
        Self::try_from(version).expect("Cargo.toml has a plain version")
    }
}

impl TryFrom<String> for Version {
    type Error = String;

    fn try_from(text: String) -> Result<Self, String> {
        let numbers: Option<Vec<u64>> = text.split('.').map(|number| number.parse().ok()).collect();
        numbers
            .and_then(|numbers| numbers.try_into().ok())
            .map(Self)
            .ok_or_else(|| format!("'{text}' is not a stan version, such as 0.1.0"))
    }
}

impl fmt::Display for Version {
    fn fmt(&self, formatter: &mut fmt::Formatter) -> fmt::Result {
        let [major, minor, patch] = self.0;
        write!(formatter, "{major}.{minor}.{patch}")
    }
}

impl PythonVersion {
    /// The versions after the 3. that stan's Ruff and ty both know. They refuse to run with any other.
    const KNOWN: RangeInclusive<u8> = 7..=15;

    /// The name Ruff uses, such as py314.
    pub fn for_ruff(self) -> String {
        format!("py3{}", self.minor)
    }
}

impl TryFrom<String> for PythonVersion {
    type Error = String;

    fn try_from(text: String) -> Result<Self, String> {
        let minor = text.strip_prefix("3.").and_then(|minor| minor.parse().ok());
        let (oldest, newest) = (Self::KNOWN.start(), Self::KNOWN.end());
        minor
            .filter(|minor| Self::KNOWN.contains(minor))
            .map(|minor| Self { minor })
            .ok_or_else(|| format!("'{text}' is not a Python version from 3.{oldest} to 3.{newest}"))
    }
}

impl fmt::Display for PythonVersion {
    fn fmt(&self, formatter: &mut fmt::Formatter) -> fmt::Result {
        write!(formatter, "3.{}", self.minor)
    }
}

impl Folder {
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl TryFrom<String> for Folder {
    type Error = String;

    fn try_from(text: String) -> Result<Self, String> {
        if text == "." || is_path(&text) {
            Ok(Self(text))
        } else {
            Err(format!("'{text}' is not a folder of the repo, such as src"))
        }
    }
}

impl BuildTag {
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl TryFrom<String> for BuildTag {
    type Error = String;

    fn try_from(text: String) -> Result<Self, String> {
        let is_allowed = |c: char| c.is_alphanumeric() || c == '_' || c == '.';
        if !text.is_empty() && text.chars().all(is_allowed) {
            Ok(Self(text))
        } else {
            Err(format!("'{text}' is not a build tag, such as integration"))
        }
    }
}

impl Glob {
    /// A glob from one of stan's own rules, which can also have a * later in a file name, such as **/test_*.py. Ruff's *
    /// crosses folders, so Ruff then also matches test_data/a.py. That is why stan.toml can't have one.
    pub fn in_rule(text: String) -> Result<Self, String> {
        let name = text.strip_prefix("**/").filter(|name| !name.contains('/'));
        if name.is_some_and(|name| is_portable(&format!("**/{}", name.replacen('*', "", 1)))) {
            return Ok(Self(text));
        }
        text.try_into()
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// The form Ruff needs. It would look for a bare file name in every folder.
    pub fn for_ruff(&self) -> String {
        if self.0.contains('/') {
            self.0.clone()
        } else {
            format!("./{}", self.0)
        }
    }

    /// The regular expression golangci-lint needs. It searches for a match anywhere in the path.
    pub fn for_golangci(&self) -> String {
        let (start, path) = match self.0.strip_prefix("**/") {
            Some(path) => ("(^|/)", path),
            None => ("^", self.0.as_str()),
        };
        let (path, end) = match path.strip_suffix("**") {
            Some(folder) => (folder, ""),
            None => (path, "$"),
        };
        // When a * comes first in a file name, any beginning will do.
        let (start, path) = path.strip_prefix('*').map_or((start, path), |ending| ("", ending));
        let escaped = path.chars().map(|c| match c {
            '*' => "[^/]*".to_owned(),
            '.' | '+' | '(' | ')' | '|' | '^' | '$' => format!("\\{c}"),
            _ => c.to_string(),
        });
        format!("{start}{}{end}", escaped.collect::<String>())
    }

    /// The form Biome needs for files to skip. It reports /** after a folder in its own config.
    pub fn for_biome(&self) -> &str {
        self.0.strip_suffix("/**").unwrap_or(&self.0)
    }
}

impl TryFrom<String> for Glob {
    type Error = String;

    fn try_from(text: String) -> Result<Self, String> {
        if is_portable(&text) {
            Ok(Self(text))
        } else {
            Err(format!(
                "tools read '{text}' in different ways; use src/file.py, src/gen/**, **/gen/**, **/file.py or **/*_pb2.py"
            ))
        }
    }
}

/// Whether text is a plain path below the repo's root, without anything a tool or a shell would treat as special.
fn is_path(text: &str) -> bool {
    let is_name = |name: &str| !matches!(name, "" | "." | "..") && name.trim() == name;
    let is_special = |c: char| c.is_control() || r#"*?[]{}!#\'""#.contains(c);
    text.split('/').all(is_name) && !text.contains(is_special)
}

fn is_portable(glob: &str) -> bool {
    let (path, is_anywhere) = match glob.strip_prefix("**/") {
        Some(path) => (path, true),
        None => (glob, false),
    };
    if let Some(folder) = path.strip_suffix("/**") {
        return is_path(folder);
    }
    // ast-grep skips nothing for a folder without /** after it, so any other glob has to name a file.
    if Path::new(path).extension().is_none() {
        return false;
    }
    // Ruff's * also crosses folders. That only makes no difference right after **/ in a file name.
    match path.strip_prefix('*') {
        Some(ending) => is_anywhere && !ending.contains('/') && is_path(ending),
        None => is_path(path),
    }
}
