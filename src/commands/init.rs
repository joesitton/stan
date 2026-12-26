//! `stan init`: write a stan.toml for a repo, from what is in the repo and a few questions.

use std::collections::BTreeSet;
use std::env;
use std::error::Error;
use std::io;
use std::path::Path;
use std::process::ExitCode;

use clap::{Args, ValueEnum};
use serde::{Deserialize, Serialize};
use toml::{Table, Value};

use crate::config::{self, Addon, Feature, Language, Preset, Runner};
use crate::languages::typescript::{INSTALL, TEST};
use crate::report::print;
use crate::values::{PythonVersion, Version};
use crate::{ask, files, git};

const HAS_CONFIG: &str = "this repo already has a stan.toml; change that one, then run stan apply";

#[derive(Args)]
pub struct Options {
    /// The languages stan manages, instead of asking; without a value, none
    #[arg(long, value_name = "LIST", value_delimiter = ',', num_args = 0.., require_equals = true)]
    languages: Option<Vec<Language>>,
    /// The oldest Python the code has to run on, such as 3.14
    #[arg(long, value_name = "VERSION", value_parser = python_version)]
    python_version: Option<PythonVersion>,
    /// What stan sets up besides the languages, instead of asking; without a value, nothing
    #[arg(long, value_name = "LIST", value_delimiter = ',', num_args = 0.., require_equals = true)]
    features: Option<Vec<Feature>>,
    /// Extra style rules, instead of asking; without a value, none
    #[arg(long, value_name = "LIST", value_delimiter = ',', num_args = 0.., require_equals = true)]
    addons: Option<Vec<Addon>>,
    /// Use the answers stan preselects without asking
    #[arg(long)]
    yes: bool,
}

/// What stan.toml says at first.
#[derive(Serialize)]
struct Answers {
    version: String,
    preset: Preset,
    languages: Vec<Language>,
    features: Vec<Feature>,
    addons: Vec<Addon>,
    #[serde(skip_serializing_if = "Option::is_none")]
    python: Option<Python>,
    #[serde(skip_serializing_if = "Option::is_none")]
    typescript: Option<Typescript>,
    #[serde(skip_serializing_if = "Option::is_none")]
    commands: Option<Commands>,
}

#[derive(Serialize)]
struct Python {
    version: String,
    source: Vec<&'static str>,
}

#[derive(Serialize)]
struct Typescript {
    runner: Runner,
}

#[derive(Serialize)]
struct Commands {
    #[serde(skip_serializing_if = "Vec::is_empty")]
    lint_extra: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    test: Option<String>,
}

/// The part of package.json that stan reads.
#[derive(Default, Deserialize)]
struct Package {
    #[serde(default)]
    scripts: Scripts,
}

/// Bun runs the pre and post scripts around the one that they are named after.
#[derive(Default, Deserialize)]
struct Scripts {
    prelint: Option<String>,
    lint: Option<String>,
    postlint: Option<String>,
    pretest: Option<String>,
    test: Option<String>,
    posttest: Option<String>,
}

/// Exits 1 when the user stops before the last answer.
pub fn run(options: &Options) -> Result<ExitCode, Box<dyn Error>> {
    let directory = env::current_dir()?;
    let root = root_without_config(&directory)?;
    if let Some(features) = &options.features {
        // Before the first question, so that nobody loses an answer to it.
        config::refuse_idle_features(features)?;
    }
    let can_ask = !options.yes && ask::has_terminal();
    let has_all = options.languages.is_some() && options.features.is_some() && options.addons.is_some();
    if !has_all && !options.yes && !can_ask {
        let message =
            "there is no terminal to ask in, so nothing was written; pass --yes for the answers stan preselects";
        return Err(message.into());
    }
    if can_ask {
        cliclack::intro("stan  set up this repo")?;
    }
    let answers = match answers(options, root, can_ask) {
        // Ctrl-C or Escape.
        Err(error) if error.kind() == io::ErrorKind::Interrupted => {
            print(|out| writeln!(out, "Nothing was written."))?;
            return Ok(ExitCode::from(1));
        }
        answers => answers?,
    };

    let settings = toml::to_string(&answers).expect("the answers are valid TOML");
    let text = format!("# How stan sets up this repo. After a change here, run stan apply.\n{settings}");
    files::create(root, config::FILE, &text).map_err(|error| match error.kind() {
        // Someone else wrote it while stan asked.
        io::ErrorKind::AlreadyExists => HAS_CONFIG.to_owned(),
        _ => format!("{}: {error}", config::FILE),
    })?;
    let done = format!("Wrote {}. Next: stan apply", config::FILE);
    if can_ask {
        cliclack::outro(done)?;
    } else {
        print(|out| writeln!(out, "{done}"))?;
    }
    Ok(ExitCode::SUCCESS)
}

/// The root of the git repo that a directory is in. An error when the repo already has a stan.toml.
fn root_without_config(directory: &Path) -> Result<&Path, String> {
    let mut folders = directory.ancestors();
    let root = folders
        .find(|folder| folder.join(".git").exists())
        .ok_or("this folder isn't in a git repo; run git init first")?;
    let mut inside = directory.ancestors().take_while(|folder| folder.starts_with(root));
    if inside.any(|folder| folder.join(config::FILE).exists()) {
        return Err(HAS_CONFIG.to_owned());
    }
    files::refuse_links(root, config::FILE)?;
    Ok(root)
}

fn features(options: &Options, can_ask: bool) -> io::Result<Vec<Feature>> {
    if let Some(given) = &options.features {
        return Ok(in_order(given));
    }
    let mut picked = Feature::value_variants().to_vec();
    loop {
        picked = pick(can_ask, "Features", name, picked)?;
        match config::refuse_idle_features(&picked) {
            Ok(()) => return Ok(picked),
            Err(problem) => cliclack::log::warning(problem)?,
        }
    }
}

/// The choices in the order that stan shows them, each once.
fn in_order<T: ValueEnum + PartialEq>(given: &[T]) -> Vec<T> {
    let choices = T::value_variants().iter();
    choices.filter(|choice| given.contains(choice)).cloned().collect()
}

fn pick<T: ValueEnum + Eq>(
    can_ask: bool,
    question: &str,
    title: fn(&T) -> String,
    preselected: Vec<T>,
) -> io::Result<Vec<T>> {
    if can_ask {
        ask::pick(question, title, &preselected)
    } else {
        Ok(preselected)
    }
}

/// What a choice is called in stan.toml.
fn name<T: ValueEnum>(choice: &T) -> String {
    let value = choice.to_possible_value().expect("no choice is hidden");
    value.get_name().to_owned()
}

fn answers(options: &Options, root: &Path, can_ask: bool) -> io::Result<Answers> {
    let languages = match &options.languages {
        Some(given) => in_order(given),
        None => pick(
            can_ask,
            "Languages",
            |language| language.title().to_owned(),
            languages_in(root)?,
        )?,
    };
    let python = if languages.contains(&Language::Python) {
        let is_go_repo = languages.contains(&Language::Go);
        Some(Python {
            version: oldest_python(options, root, can_ask)?.to_string(),
            source: source_folders(&files_in(root, Language::Python, is_go_repo)?),
        })
    } else if options.python_version.is_some() {
        return Err(io::Error::other("--python-version needs python in --languages"));
    } else {
        None
    };
    let typescript = languages.contains(&Language::Typescript);
    let commands = if typescript {
        commands_in(root, &languages)?
    } else {
        None
    };
    Ok(Answers {
        version: Version::current().to_string(),
        preset: Preset::Base,
        languages,
        features: features(options, can_ask)?,
        addons: match &options.addons {
            Some(given) => in_order(given),
            None => pick(can_ask, "Style add-ons", name, vec![Addon::Docs])?,
        },
        python,
        typescript: typescript.then_some(Typescript { runner: Runner::Bun }),
        commands,
    })
}

fn languages_in(root: &Path) -> io::Result<Vec<Language>> {
    let is_go_repo = !files_in(root, Language::Go, true)?.is_empty();
    let mut found = Vec::new();
    for language in Language::ALL {
        if !files_in(root, language, is_go_repo)?.is_empty() {
            found.push(language);
        }
    }
    Ok(found)
}

/// The repo's source files in a language, without those that git ignores. In a Go repo, the vendor folder doesn't count.
fn files_in(root: &Path, language: Language, is_go_repo: bool) -> io::Result<BTreeSet<String>> {
    let globs = language.files().iter().map(|name| format!("**/{name}"));
    let skipped = is_go_repo.then(config::go_vendor);
    git::own_files(root, globs, &skipped).map_err(io::Error::other)
}

fn oldest_python(options: &Options, root: &Path, can_ask: bool) -> io::Result<PythonVersion> {
    if let Some(given) = options.python_version {
        return Ok(given);
    }
    let problem = match python_in(root)? {
        Ok(Some(found)) => return Ok(found),
        Ok(None) => None,
        Err(problem) => Some(problem),
    };
    if !can_ask {
        let problem = problem.unwrap_or_else(|| "this repo doesn't say which Python it needs".to_owned());
        let message = format!("{problem}; pass --python-version, such as 3.14");
        return Err(io::Error::other(message));
    }
    if let Some(problem) = problem {
        cliclack::log::warning(problem)?;
    }
    let answer: String = cliclack::input("Python version")
        .placeholder("the oldest one the code has to run on, such as 3.14")
        .validate(|text: &String| python_version(text).map(|_| ()))
        .interact()?;
    python_version(&answer).map_err(io::Error::other)
}

fn python_version(text: &str) -> Result<PythonVersion, String> {
    text.to_owned().try_into()
}

/// The oldest Python that pyproject.toml allows, or else the one in .python-version. The inner error is about a version
/// that stan can't use. It doesn't fall back to .python-version, which can name a newer one than the code has to run on.
fn python_in(root: &Path) -> io::Result<Result<Option<PythonVersion>, String>> {
    let read = |path: &str| {
        let text = files::read(root, path).map_err(|error| io::Error::other(format!("{path}: {error}")))?;
        io::Result::Ok(text.unwrap_or_default())
    };
    let project: Table = read("pyproject.toml")?
        .parse()
        .map_err(|error| io::Error::other(format!("pyproject.toml: {error}")))?;
    let required = project
        .get("project")
        .and_then(|project| project.get("requires-python"));
    let oldest = oldest_allowed(required.and_then(Value::as_str).unwrap_or_default());
    if !matches!(oldest, Ok(None)) {
        return Ok(oldest.map_err(|problem| format!("requires-python in pyproject.toml: {problem}")));
    }
    let pinned = read(".python-version")?;
    let mut lines = pinned.lines().map(str::trim);
    let version = lines.find(|line| !line.is_empty() && !line.starts_with('#'));
    let version = version.map(without_patch).transpose();
    Ok(version.map_err(|problem| format!(".python-version: {problem}")))
}

/// The highest lower limit in a requires-python such as ">=3.12, <4". None when it only has other limits.
fn oldest_allowed(required: &str) -> Result<Option<PythonVersion>, String> {
    let limits = required.split(',').map(str::trim);
    let is_lower = |limit: &&str| !limit.is_empty() && !limit.starts_with('<') && !limit.starts_with("!=");
    let versions = limits
        .filter(is_lower)
        .map(|limit| without_patch(limit.trim_start_matches(['>', '=', '~']).trim()));
    let versions: Vec<PythonVersion> = versions.collect::<Result<_, _>>()?;
    Ok(versions.into_iter().max())
}

/// Such as 3.13 for 3.13.2, and also for 3.13.*.
fn without_patch(version: &str) -> Result<PythonVersion, String> {
    let parts: Vec<&str> = version.split('.').take(2).collect();
    // The error should repeat all of what the repo says.
    python_version(&parts.join(".")).or_else(|_| python_version(version))
}

/// The folders that hold Python code. ty fails on one that isn't there. For a package in the root, that has to be the
/// root itself, because Ruff looks for the repo's own packages inside these folders.
fn source_folders(paths: &BTreeSet<String>) -> Vec<&'static str> {
    let usual = ["src", "tests"];
    let is_in = |path: &String, folder: &str| path.split_once('/').is_some_and(|(first, _)| first == folder);
    let mut folders = Vec::new();
    if paths.is_empty() || paths.iter().any(|path| !usual.iter().any(|folder| is_in(path, folder))) {
        folders.push(".");
    }
    folders.extend(
        usual
            .iter()
            .filter(|folder| paths.iter().any(|path| is_in(path, folder))),
    );
    folders
}

/// The lint and test scripts in package.json, which can check more than stan does. They need the repo's packages, and a
/// fresh clone has none yet.
fn commands_in(root: &Path, languages: &[Language]) -> io::Result<Option<Commands>> {
    let path = "package.json";
    let named = |error: String| io::Error::other(format!("{path}: {error}"));
    let Some(text) = files::read(root, path).map_err(|error| named(error.to_string()))? else {
        return Ok(None);
    };
    let package: Package = serde_json::from_str(&text).map_err(|error| named(error.to_string()))?;
    let scripts = package.scripts;
    // stan runs Biome itself, and the repo's own version may not know the settings that stan writes.
    let is_only_biome = |script: &str| {
        let command = script.strip_suffix(" .").unwrap_or(script);
        let is_alone = scripts.prelint.is_none() && scripts.postlint.is_none();
        is_alone && ["biome check", "biome ci", "biome lint"].contains(&command)
    };
    let is_only_bun = |script: &str| script == TEST && scripts.pretest.is_none() && scripts.posttest.is_none();
    // A script that starts stan's command would start itself again and again. mise has four ways to write that.
    let is_loop = |script: &str, task: &str| {
        let mut starts = ["mise", "mise r", "mise run", "mise tasks run"].iter();
        starts.any(|start| script == format!("{start} {task}"))
    };
    let lint = scripts.lint.as_deref();
    let lint = lint.filter(|script| !is_loop(script, "lint") && !is_only_biome(script));
    let lint_extra = lint.map_or_else(Vec::new, |_| vec![INSTALL.to_owned(), "bun run lint".to_owned()]);
    // A test command in stan.toml replaces those of every language, so another language would lose its tests.
    let test = scripts.test.as_deref().filter(|_| languages == [Language::Typescript]);
    let test = test.filter(|script| !is_loop(script, "test") && !is_only_bun(script));
    let test = test.map(|_| format!("{INSTALL} && bun run test"));
    let is_empty = lint_extra.is_empty() && test.is_none();
    Ok((!is_empty).then_some(Commands { lint_extra, test }))
}
