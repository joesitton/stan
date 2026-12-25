//! Ways around the rules: configs, ignore files, commands and tool versions that win over what stan generates.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use jsonc_parser::{ParseOptions, parse_to_serde_value};
use serde::Deserialize;
use serde::de::DeserializeOwned;
use serde_json::{Value, json};
use toml::Table;

use crate::config::Repo;
use crate::files::Change;
use crate::languages::{OtherConfigs, toolchains};
use crate::outputs::{conga, mise, tsconfig};
use crate::problems::{Kind, Problem};
use crate::rules::Rule;

const PYPROJECT: &str = "pyproject.toml";
const TSCONFIG: &str = "tsconfig.json";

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

/// The parts of a tsconfig.json that can loosen stan's settings.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct TsConfig {
    extends: Option<Extends>,
    #[serde(default)]
    compiler_options: BTreeMap<String, Value>,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum Extends {
    One(String),
    Several(Vec<String>),
}

/// The changes are those that `stan apply` would make.
pub fn problems(repo: &Repo, rules: &[Rule], changes: &[Change]) -> Result<Vec<Problem>, String> {
    let rules = repo.config.active(rules);
    let mut problems = Vec::new();
    let toolchains = toolchains(&repo.config, &rules);
    let conga = conga::rule(&repo.config, &rules).map(|_| &conga::OTHER_CONFIGS);
    let configs = toolchains.iter().flat_map(|toolchain| &toolchain.other_configs);
    for configs in configs.chain(conga) {
        problems.extend(other_configs(repo, configs)?);
    }
    if let Some(options) = tsconfig::options(&rules) {
        problems.extend(loose_types(repo, options)?);
    }
    problems.extend(hidden_code(repo)?);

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

/// The config files in the repo that a tool uses instead of stan's settings.
fn other_configs(repo: &Repo, configs: &OtherConfigs) -> Result<Vec<Problem>, String> {
    let in_root = configs.root.iter().filter(|name| repo.root.join(name).is_file());
    let mut paths: Vec<String> = in_root.map(|&name| name.to_owned()).collect();
    // Without a name, git would list every file.
    if !configs.below.is_empty() {
        let options = ["--cached", "--others", "--exclude-standard"];
        let listed = git_files(repo, &options, configs.below)?;
        paths.extend(listed.into_iter().filter(|path| path.contains('/')));
    }

    let tool = configs.tool;
    let mut problems = Vec::new();
    for path in paths {
        let Some(settings) = settings_in(&repo.root, &path, &tool.to_lowercase())? else {
            continue;
        };
        let (message, fix) = if configs.has_managed {
            (
                format!("A second {tool} config overrides the managed one"),
                format!("Delete {settings} and add an [[exception]] with a reason to stan.toml"),
            )
        } else {
            (
                format!("A {tool} config changes what is checked"),
                format!("Delete {settings}; {tool}'s settings come from stan.toml"),
            )
        };
        problems.push(Problem {
            kind: Kind::ExtraConfig,
            path,
            message,
            fix,
        });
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

/// tsc reads the repo's own tsconfig.json. stan's options only count when that file extends them last, because a later
/// one wins, and doesn't set them differently itself.
fn loose_types(repo: &Repo, options: &Table) -> Result<Option<Problem>, String> {
    let problem = |kind, message: String, fix: String| {
        Some(Problem {
            kind,
            path: TSCONFIG.to_owned(),
            message,
            fix,
        })
    };
    let managed = format!("./{}", tsconfig::PATH);
    let text = match fs::read_to_string(repo.root.join(TSCONFIG)) {
        Ok(text) => text,
        Err(error) if error.kind() == io::ErrorKind::NotFound => {
            let message = "Missing, so tsc has nothing to check".to_owned();
            let fix = format!("Create it, with \"extends\": \"{managed}\"");
            return Ok(problem(Kind::Missing, message, fix));
        }
        Err(error) => return Err(format!("{TSCONFIG}: {error}")),
    };
    let own: TsConfig =
        parse_to_serde_value(&text, &ParseOptions::default()).map_err(|error| format!("{TSCONFIG}: {error}"))?;

    let last = match &own.extends {
        Some(Extends::One(path)) => Some(path),
        Some(Extends::Several(paths)) => paths.last(),
        None => None,
    };
    if last != Some(&managed) {
        let message = format!("Doesn't extend {} last", tsconfig::PATH);
        let fix = format!("Put \"{managed}\" at the end of its extends");
        return Ok(problem(Kind::LooseTypes, message, fix));
    }
    let is_changed = |name: &str, value: &Value| {
        let managed = options.get(name).map(|managed| json!(managed));
        managed.is_some_and(|managed| managed != *value)
    };
    let changed = own
        .compiler_options
        .iter()
        .filter(|(name, value)| is_changed(name, value));
    let changed: Vec<&str> = changed.map(|(name, _)| name.as_str()).collect();
    if changed.is_empty() {
        return Ok(None);
    }
    let message = format!("Changes stan's setting for {}", changed.join(", "));
    let fix = "Delete it there; to check types less strictly, add an [[exception]] with a reason to stan.toml";
    Ok(problem(Kind::LooseTypes, message, fix.to_owned()))
}

/// Lint tools skip what .gitignore and .ignore match, even when git tracks it.
fn hidden_code(repo: &Repo) -> Result<Option<Problem>, String> {
    let names = repo.config.files();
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
