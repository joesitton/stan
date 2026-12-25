//! Ways around the rules: configs, ignore files, commands and tool versions that win over what stan generates.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use serde::Deserialize;
use serde::de::DeserializeOwned;
use toml::Table;

use crate::config::Repo;
use crate::files::Change;
use crate::languages::toolchains;
use crate::outputs::{conga, mise, ruff};
use crate::problems::{Kind, Problem};
use crate::rules::Rule;

const PYPROJECT: &str = "pyproject.toml";

/// The versions in use of each tool, by the name its config gives it.
type Tools = BTreeMap<String, Vec<Tool>>;

/// A command, as mise lists it.
#[derive(Deserialize)]
struct Task {
    name: String,
    source: PathBuf,
}

/// One version of a tool, as mise lists it.
#[derive(Deserialize)]
struct Tool {
    requested_version: Option<String>,
    source: Option<Source>,
}

#[derive(Deserialize)]
struct Source {
    /// Missing when the version comes from an environment variable.
    path: Option<PathBuf>,
}

/// The changes are those that `stan apply` would make.
pub fn problems(repo: &Repo, rules: &[Rule], changes: &[Change]) -> Result<Vec<Problem>, String> {
    let rules = repo.config.active(rules);
    let mut problems = Vec::new();
    if repo.config.python().is_some() {
        problems.extend(nearer_configs(repo, "Ruff", &[ruff::PATH, ".ruff.toml"])?);
        problems.extend(ty_configs(repo)?);
    }
    if conga::rule(&repo.config, &rules).is_some() {
        problems.extend(nearer_configs(repo, "conga", &[conga::PATH])?);
    }
    problems.extend(hidden_code(repo, &rules)?);

    let expected = mise::settings(&repo.config, &rules);
    let tasks: Vec<Task> = ask_mise(repo, &["tasks", "ls", "--hidden", "--json"])?;
    let tools: Tools = ask_mise(repo, &["ls", "--current", "--json"])?;
    problems.extend(redefined_commands(repo, &expected, &tasks));
    problems.extend(other_tool_versions(repo, &expected, &tools));
    // When stan's file is missing or edited, that is the problem to fix first.
    if changes.iter().all(|change| change.path != mise::PATH) {
        problems.extend(left_out(&expected, &tasks, &tools));
    }
    Ok(problems)
}

/// The configs that win over the managed one, for a tool that uses the one nearest to each file. The managed one is the
/// first of the names. In one folder, every name wins over pyproject.toml.
fn nearer_configs(repo: &Repo, tool: &str, names: &[&str]) -> Result<Vec<Problem>, String> {
    let options = ["--cached", "--others", "--exclude-standard"];
    let mut problems = Vec::new();
    for path in git_files(repo, &options, &[names, &[PYPROJECT]].concat())? {
        if path == names[0] || path == PYPROJECT {
            continue;
        }
        if let Some(settings) = settings_in(&repo.root, &path, &tool.to_lowercase())? {
            problems.push(Problem {
                kind: Kind::ExtraConfig,
                path,
                message: format!("A second {tool} config overrides the managed one"),
                fix: format!("Delete {settings} and add an [[exception]] with a reason to stan.toml"),
            });
        }
    }
    Ok(problems)
}

/// The files with one of these names that git lists, in any folder. Leaves out generated code.
fn git_files(repo: &Repo, options: &[&str], names: &[&str]) -> Result<BTreeSet<String>, String> {
    let wanted = names.iter().map(|name| format!(":(glob)**/{name}"));
    let excluded = repo.config.exclude.iter();
    let excluded = excluded.map(|glob| format!(":(exclude,glob){}", glob.as_str()));
    let mut git = Command::new("git");
    git.args(["ls-files", "-z"]).args(options);
    git.arg("--").args(wanted).args(excluded);

    let listed = output(git.current_dir(&repo.root))?;
    // git still lists a tracked file after it is deleted.
    let exists = |path: &&str| repo.root.join(path).is_file();
    let paths = listed.split_terminator('\0').filter(exists);
    Ok(paths.map(str::to_owned).collect())
}

/// What a program prints. An error names the program and repeats what it reported.
fn output(command: &mut Command) -> Result<String, String> {
    let program = command.get_program().display().to_string();
    let done = command
        .stdin(Stdio::null())
        .output()
        .map_err(|error| match error.kind() {
            io::ErrorKind::NotFound => format!("stan check needs {program}, which isn't installed"),
            _ => format!("{program}: {error}"),
        })?;
    if !done.status.success() {
        let reported = String::from_utf8_lossy(&done.stderr);
        return Err(format!("{program} failed: {}", reported.trim()));
    }
    String::from_utf8(done.stdout).map_err(|_| format!("{program} printed text that is not UTF-8"))
}

/// What to delete from the repo to remove a tool's settings in a file. None when a pyproject.toml has none.
fn settings_in(root: &Path, path: &str, tool: &str) -> Result<Option<String>, String> {
    if !path.ends_with(PYPROJECT) {
        return Ok(Some("it".to_owned()));
    }
    let fail = |problem: &str| format!("{path}: {problem}");
    let text = fs::read_to_string(root.join(path)).map_err(|error| fail(&error.to_string()))?;
    let table: Table = text
        .parse()
        .map_err(|error: toml::de::Error| fail(error.to_string().trim_end()))?;
    let has_settings = table.get("tool").is_some_and(|tools| tools.get(tool).is_some());
    Ok(has_settings.then(|| format!("its [tool.{tool}] table")))
}

/// ty only reads the config of the folder it runs in, which is the root.
fn ty_configs(repo: &Repo) -> Result<Vec<Problem>, String> {
    let mut problems = Vec::new();
    for path in [PYPROJECT, "ty.toml"] {
        if !repo.root.join(path).is_file() {
            continue;
        }
        if let Some(settings) = settings_in(&repo.root, path, "ty")? {
            problems.push(Problem {
                kind: Kind::ExtraConfig,
                path: path.to_owned(),
                message: "A ty config changes what is checked".to_owned(),
                fix: format!("Delete {settings}; ty's settings come from stan.toml"),
            });
        }
    }
    Ok(problems)
}

/// Lint tools skip what .gitignore and .ignore match, even when git tracks it.
fn hidden_code(repo: &Repo, rules: &[&Rule]) -> Result<Option<Problem>, String> {
    let toolchains = toolchains(&repo.config, rules);
    let names = toolchains.iter().flat_map(|toolchain| toolchain.files);
    let names: Vec<&str> = names.copied().collect();
    // Without a name, git would list every file.
    if names.is_empty() {
        return Ok(None);
    }
    let mut hidden = BTreeSet::new();
    for ignored_by in ["--exclude-standard", "--exclude-per-directory=.ignore"] {
        hidden.extend(git_files(repo, &["--cached", "--ignored", ignored_by], &names)?);
    }
    let number = hidden.len();
    let (what, them) = match number {
        1 => ("this file from lint".to_owned(), "it"),
        _ => (format!("{number} files from lint, starting with this one"), "them"),
    };
    Ok(hidden.pop_first().map(|path| Problem {
        kind: Kind::HiddenCode,
        path,
        message: format!("An ignore file hides {what}"),
        fix: format!("Stop ignoring {them}; generated code goes in exclude in stan.toml"),
    }))
}

/// Ask mise for JSON. stan never trusts the repo's settings, because trusted settings can run code. In CI, mise trusts
/// them by itself.
fn ask_mise<T: DeserializeOwned>(repo: &Repo, arguments: &[&str]) -> Result<T, String> {
    let text = output(Command::new("mise").args(arguments).current_dir(&repo.root))?;
    serde_json::from_str(&text).map_err(|error| format!("mise printed something stan can't read: {error}"))
}

fn redefined_commands(repo: &Repo, expected: &mise::Mise, tasks: &[Task]) -> Vec<Problem> {
    let replaced = |name: &String| {
        let task = tasks.iter().find(|task| task.name == *name)?;
        let path = other_file(repo, &task.source)?;
        Some(Problem {
            kind: Kind::RedefinedCommand,
            path,
            message: format!("Replaces stan's {name} command"),
            fix: match name.as_str() {
                "lint" => "Delete it there; extra checks go in lint_extra under [commands] in stan.toml".to_owned(),
                "test" | "typecheck" => format!("Move it to {name} under [commands] in stan.toml"),
                _ => "Delete it there".to_owned(),
            },
        })
    };
    expected.tasks.keys().filter_map(replaced).collect()
}

/// A file's path in the repo. None for the one stan generates, and for the user's own settings outside the repo.
fn other_file(repo: &Repo, path: &Path) -> Option<String> {
    let path = path.strip_prefix(&repo.root).ok()?;
    (path != Path::new(mise::PATH)).then(|| path.display().to_string())
}

fn other_tool_versions(repo: &Repo, expected: &mise::Mise, tools: &Tools) -> Vec<Problem> {
    let mut problems = Vec::new();
    for (name, version) in &expected.tools {
        let same = tools.iter().filter(|(listed, _)| short(listed) == short(name));
        for (listed, tool) in same.flat_map(|(listed, uses)| uses.iter().map(move |tool| (listed, tool))) {
            let used = tool.requested_version.as_deref().unwrap_or(version);
            let source = tool.source.as_ref().and_then(|source| source.path.as_ref());
            let path = source.and_then(|path| other_file(repo, path));
            if let Some(path) = path.filter(|_| used != *version) {
                problems.push(Problem {
                    kind: Kind::OtherToolVersion,
                    path,
                    message: format!("Uses {listed} {used} instead of {version}"),
                    fix: "Delete it there; stan's rules are tested with its own version".to_owned(),
                });
            }
        }
    }
    problems
}

/// A tool's name without where it comes from: both ruff and aqua:astral-sh/ruff install ruff.
fn short(name: &str) -> &str {
    name.rsplit(['/', ':']).next().unwrap_or(name)
}

/// What stan's file asks mise for, but mise doesn't list, such as a tool that a setting turns off.
fn left_out(expected: &mise::Mise, tasks: &[Task], tools: &Tools) -> Option<Problem> {
    let is_command = |name: &str| tasks.iter().any(|task| task.name == name);
    let missing_tools = expected.tools.keys().copied();
    let missing_tools = missing_tools.filter(|name| !tools.contains_key(*name));
    let missing_commands = expected.tasks.keys().map(String::as_str);
    let missing_commands = missing_commands.filter(|name| !is_command(name));
    let names: Vec<&str> = missing_tools.chain(missing_commands).collect();
    (!names.is_empty()).then(|| Problem {
        kind: Kind::LeftOut,
        path: mise::PATH.to_owned(),
        message: format!("mise leaves out {} from this file", names.join(", ")),
        fix: "Look for the setting that does this, such as disable_tools in mise.toml, and delete it".to_owned(),
    })
}
