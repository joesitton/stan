//! Compare the files a repo should have with the ones it has, and write the difference.

use std::collections::HashSet;
use std::fs::{self, Permissions};
use std::io::{self, Write};
use std::os::unix::fs::PermissionsExt;
use std::path::Path;

use serde::Serialize;
use similar::TextDiff;
use tempfile::NamedTempFile;

use crate::config::{self, Repo};

/// In the first line of every generated file. It is how stan knows its own files.
pub const MARK: &str = "Managed by stan. Change stan.toml instead.";

/// The repo's own rules. An older stan kept generated files in here.
pub const FOLDER: &str = ".stan";

const SECTION_START: &str = "stan:start";
const SECTION_END: &str = "stan:end";

/// What a repo should have at a path.
pub enum Output {
    /// The whole file is stan's. Without text, the repo doesn't need it.
    File { path: String, text: Option<String> },
    /// The file is the repo's, apart from one marked section. Without text, the repo doesn't need the section.
    Section {
        path: &'static str,
        comment: Comment,
        text: Option<String>,
    },
}

/// How a kind of file writes a comment.
#[derive(Clone, Copy)]
pub enum Comment {
    Hash,
    Html,
}

#[derive(Clone, Copy, Eq, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Action {
    New,
    Update,
    /// Change only stan's section.
    Edit,
    /// Overwrite a file stan didn't write.
    Replace,
    Delete,
}

/// A file that is not as it should be.
pub struct Change {
    /// Relative to the repo's root.
    pub path: String,
    pub action: Action,
    before: String,
    after: String,
}

impl Output {
    pub fn path(&self) -> &str {
        match self {
            Self::File { path, .. } => path,
            Self::Section { path, .. } => path,
        }
    }

    /// Whether the repo should have the file or the section.
    pub fn is_needed(&self) -> bool {
        !matches!(self, Self::File { text: None, .. } | Self::Section { text: None, .. })
    }
}

impl Comment {
    fn line(self, text: &str) -> String {
        match self {
            Self::Hash => format!("# {text}"),
            Self::Html => format!("<!-- {text} -->"),
        }
    }
}

impl Change {
    pub fn diff(&self) -> String {
        let (before, after) = (format!("a/{}", self.path), format!("b/{}", self.path));
        TextDiff::from_lines(&self.before, &self.after)
            .unified_diff()
            .header(&before, &after)
            .to_string()
    }

    pub fn write(&self, root: &Path) -> Result<(), String> {
        let path = root.join(&self.path);
        let result = if self.action == Action::Delete {
            delete(&path)
        } else {
            write(&path, path.parent().unwrap_or(root), &self.after)
        };
        result.map_err(|error| format!("{}: {error}", self.path))
    }
}

/// The files that are not as they should be, sorted by path.
pub fn changes(repo: &Repo, outputs: &[Output]) -> Result<Vec<Change>, String> {
    let mut changes = Vec::new();
    for output in outputs {
        changes.extend(compare(&repo.root, output)?);
    }
    let known: HashSet<&str> = outputs.iter().map(Output::path).collect();
    add_leftovers(&repo.root, FOLDER, &known, &mut changes)?;
    if let Some(after) = repo.restamped() {
        refuse_links(&repo.root, config::FILE)?;
        changes.push(Change {
            path: config::FILE.to_owned(),
            action: Action::Update,
            before: repo.text.clone(),
            after,
        });
    }
    changes.sort_by(|a, b| a.path.cmp(&b.path));
    Ok(changes)
}

/// Refuse to write a file when that would go through a symlink.
pub fn refuse_links(root: &Path, path: &str) -> Result<(), String> {
    link_in(root, path).map_or(Ok(()), |link| Err(refusal(link)))
}

/// Put a new file in a folder. The error is AlreadyExists when there is one by that name.
pub fn create(folder: &Path, name: &str, text: &str) -> io::Result<()> {
    temporary(folder, text)?.persist_noclobber(folder.join(name))?;
    Ok(())
}

/// A file's text, or None when there is no such file.
pub fn read(root: &Path, path: &str) -> io::Result<Option<String>> {
    match fs::read_to_string(root.join(path)) {
        Ok(text) => Ok(Some(text)),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error),
    }
}

/// Whether stan wrote a file with this text.
pub fn is_managed(text: &str) -> bool {
    text.lines().next().is_some_and(|line| line.contains(MARK))
}

/// Delete a file, and the folders that leaves empty.
fn delete(path: &Path) -> io::Result<()> {
    fs::remove_file(path)?;
    // A folder that still holds something can't be removed, which ends the walk up.
    let _ = path.ancestors().skip(1).try_for_each(fs::remove_dir);
    Ok(())
}

/// Put a file in place in one step, so that a write that fails halfway leaves the old one whole.
fn write(path: &Path, folder: &Path, text: &str) -> io::Result<()> {
    fs::create_dir_all(folder)?;
    let file = temporary(folder, text)?;
    match fs::metadata(path) {
        Ok(old) => file.as_file().set_permissions(old.permissions())?,
        Err(error) if error.kind() == io::ErrorKind::NotFound => {}
        Err(error) => return Err(error),
    }
    file.persist(path)?;
    Ok(())
}

/// A file with the text, which goes away again unless it gets a name.
fn temporary(folder: &Path, text: &str) -> io::Result<NamedTempFile> {
    let mut file = tempfile::Builder::new()
        .prefix(".stan-")
        .permissions(Permissions::from_mode(0o666))
        .tempfile_in(folder)?;
    file.write_all(text.as_bytes())?;
    Ok(file)
}

fn compare(root: &Path, output: &Output) -> Result<Option<Change>, String> {
    let path = output.path();
    if let Some(link) = link_in(root, path) {
        // stan never makes links, so one at a path the repo doesn't need isn't stan's.
        return if output.is_needed() {
            Err(refusal(link))
        } else {
            Ok(None)
        };
    }
    let before = match read(root, path) {
        Ok(before) => before,
        // Neither is a file that isn't text.
        Err(error) if error.kind() == io::ErrorKind::InvalidData && !output.is_needed() => return Ok(None),
        Err(error) => return Err(format!("{path}: {error}")),
    };
    let after = match output {
        Output::File { text, .. } => text.clone(),
        Output::Section { comment, text, .. } => {
            let file = before.as_deref().unwrap_or_default();
            let after = with_section(file, *comment, text.as_deref()).ok_or_else(|| {
                let [start, end] = [SECTION_START, SECTION_END].map(|marker| comment.line(marker));
                format!("{path}: needs one '{start}' line with one '{end}' line below it")
            })?;
            // Without its section, a file that held nothing else goes too.
            (!after.is_empty() || before.as_deref() == Some("")).then_some(after)
        }
    };
    let is_section = matches!(output, Output::Section { .. });
    let action = match (&before, &after) {
        (before, after) if before == after => return Ok(None),
        (None, _) => Action::New,
        (Some(_), Some(_)) if is_section => Action::Edit,
        (Some(before), Some(_)) if is_managed(before) => Action::Update,
        (Some(_), Some(_)) => Action::Replace,
        (Some(before), None) if is_section || is_managed(before) => Action::Delete,
        (Some(_), None) => return Ok(None),
    };
    Ok(Some(Change {
        path: path.to_owned(),
        action,
        before: before.unwrap_or_default(),
        after: after.unwrap_or_default(),
    }))
}

/// The outermost symlink on the way to a path. Writing through one could change files outside the repo.
fn link_in<'p>(root: &Path, path: &'p str) -> Option<&'p Path> {
    let is_link = |part: &&Path| !part.as_os_str().is_empty() && root.join(part).is_symlink();
    Path::new(path).ancestors().filter(is_link).last()
}

fn refusal(link: &Path) -> String {
    let message = "stan doesn't write through symlinks; replace it with a real file or folder";
    format!("{}: {message}", link.display())
}

/// A file with stan's section written again in place, or added at the end. Without a section to write, the file loses the
/// one it has. None when its markers don't pair up.
fn with_section(file: &str, comment: Comment, section: Option<&str>) -> Option<String> {
    let [start, end] = [SECTION_START, SECTION_END].map(|marker| comment.line(marker));
    let block = section.map(|section| format!("{start}\n{}\n{section}{end}\n", comment.line(MARK)));
    let lines: Vec<&str> = file.split_inclusive('\n').collect();
    let find = |marker: &str| -> Vec<usize> {
        let is_marker = |&index: &usize| lines[index].trim_end() == marker;
        (0..lines.len()).filter(is_marker).collect()
    };
    match (&find(&start)[..], &find(&end)[..]) {
        ([], []) => {
            let Some(block) = block else {
                return Some(file.to_owned());
            };
            let gap = match file {
                "" => "",
                file if file.ends_with('\n') => "\n",
                _ => "\n\n",
            };
            Some(format!("{file}{gap}{block}"))
        }
        (&[start], &[end]) if start < end => {
            let (above, below) = (&lines[..start], &lines[end + 1..]);
            Some(match block {
                Some(block) => format!("{}{block}{}", above.concat(), below.concat()),
                None => without_section(above, below),
            })
        }
        _ => None,
    }
}

/// The lines around a section that goes. An empty line stays between them, because Markdown would otherwise make one
/// paragraph of the text above and below.
fn without_section(above: &[&str], below: &[&str]) -> String {
    let is_empty = |line: Option<&&str>| line.is_none_or(|line| line.trim().is_empty());
    let (above, gap) = match (is_empty(above.last()), is_empty(below.first())) {
        // The empty line above came with the section.
        (true, true) => (&above[..above.len().saturating_sub(1)], ""),
        (false, false) => (above, "\n"),
        _ => (above, ""),
    };
    format!("{}{gap}{}", above.concat(), below.concat())
}

/// Add the generated files in a folder that this version no longer knows, such as those of a renamed rule.
fn add_leftovers(root: &Path, folder: &str, known: &HashSet<&str>, changes: &mut Vec<Change>) -> Result<(), String> {
    let fail = |error: io::Error| format!("{folder}: {error}");
    let entries = match fs::read_dir(root.join(folder)) {
        Ok(entries) => entries,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(()),
        Err(error) => return Err(fail(error)),
    };
    for entry in entries {
        let entry = entry.map_err(fail)?;
        let path = format!("{folder}/{}", entry.file_name().display());
        if entry.file_type().map_err(fail)?.is_dir() {
            add_leftovers(root, &path, known, changes)?;
        } else if !known.contains(path.as_str()) {
            changes.extend(compare(root, &Output::File { path, text: None })?);
        }
    }
    Ok(())
}
