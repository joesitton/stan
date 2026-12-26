//! `stan.toml`: find it, read it, and refuse a mistake with its line.

use std::fs;
use std::io;
use std::ops::Range;
use std::path::{Path, PathBuf};

use clap::ValueEnum;
use serde::{Deserialize, Serialize};
use toml::Spanned;

use crate::rules::{self, Enforcement, Rule};
use crate::values::{BuildTag, Folder, Glob, PythonVersion, Version};
use crate::{cargo, custom};

pub const FILE: &str = "stan.toml";

/// A repo with a stan.toml.
pub struct Repo {
    pub root: PathBuf,
    pub config: Config,
    /// What stan.toml says, word for word.
    pub text: String,
    /// stan's own rules and those in the repo's .stan folder, sorted by id.
    pub rules: Vec<Rule>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Config {
    /// The stan version that generated the repo's files.
    version: Spanned<Version>,
    pub preset: Preset,
    languages: Spanned<Vec<Language>>,
    features: Option<Spanned<Vec<Feature>>>,
    #[serde(default)]
    addons: Vec<Addon>,
    /// Generated code, which the tools skip. Only tsc, rustfmt and Clippy can't: they read whatever the code leads to.
    #[serde(default)]
    pub exclude: Vec<Glob>,
    python: Option<Python>,
    typescript: Option<Typescript>,
    #[serde(default)]
    pub go: Go,
    #[serde(default)]
    pub ci: Ci,
    #[serde(default)]
    pub commands: Commands,
    #[serde(default)]
    pub own_build: OwnBuild,
    releases: Option<Releases>,
    #[serde(default, rename = "exception")]
    exceptions: Vec<Exception>,
}

#[derive(Clone, Copy, Debug, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Preset {
    Base,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize, ValueEnum)]
#[serde(rename_all = "lowercase")]
pub enum Language {
    Python,
    Typescript,
    Go,
    Rust,
}

/// What stan sets up besides the languages. stan init shows the text above each one.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize, ValueEnum)]
#[serde(rename_all = "lowercase")]
pub enum Feature {
    /// Checks before each commit and push.
    Hooks,
    /// Checks on GitHub, which also cover the repo's own workflows.
    Ci,
    /// A section of AGENTS.md about the rules.
    Agents,
    /// A search for secrets, in the hooks and in CI.
    Secrets,
    /// Updates of the actions that the repo's own workflows use.
    Dependencies,
    /// Releases of a Rust program on GitHub. stan init leaves this out, because it needs a table of its own.
    #[value(skip)]
    Releases,
}

/// Rules for something that only some repos have. Each one is a folder of rules. stan init shows the text above each one.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize, ValueEnum)]
#[serde(rename_all = "lowercase")]
pub enum Addon {
    /// Short README, docs updated in the same change.
    Docs,
    /// Exit codes, JSON output, no surprise writes.
    Cli,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Python {
    pub version: PythonVersion,
    /// The folders that hold the repo's own code.
    pub source: Vec<Folder>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Typescript {
    /// What installs the packages and runs the tests.
    pub runner: Runner,
}

#[derive(Clone, Copy, Debug, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Runner {
    Bun,
}

#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Go {
    /// Files that ask for one of these are checked too. Go skips the ones that ask for any other.
    #[serde(default)]
    pub tags: Vec<BuildTag>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Ci {
    /// Run the checks on macOS too, and not only on Linux.
    #[serde(default)]
    pub macos: bool,
}

#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Commands {
    /// Runs after stan's own lint commands.
    #[serde(default)]
    pub lint_extra: Vec<String>,
    /// Replaces stan's test command.
    pub test: Option<String>,
    /// Replaces stan's typecheck command.
    pub typecheck: Option<String>,
}

/// Commands that run a tool from the code in this repo. The published version could disagree with a change to it, and
/// lint would never pass.
#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OwnBuild {
    pub conga: Option<Spanned<String>>,
    pub stan: Option<Spanned<String>>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Releases {
    /// The program to release, by its name in Cargo.toml.
    binary: Spanned<String>,
}

/// A rule that is off, for some paths or for the whole repo.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Exception {
    rule: Spanned<String>,
    /// None covers the whole repo.
    paths: Option<Spanned<Vec<Glob>>>,
    reason: Spanned<String>,
}

/// The one key every version of stan.toml has.
#[derive(Deserialize)]
struct Stamp {
    version: Spanned<Version>,
}

/// Where a mistake is in stan.toml, and what is wrong.
type Mistake = (Range<usize>, String);

impl Repo {
    /// The text of stan.toml with this program's version, or None when it already has it.
    pub fn restamped(&self) -> Option<String> {
        let version = &self.config.version;
        if *version.get_ref() == Version::current() {
            return None;
        }
        let mut text = self.text.clone();
        text.replace_range(version.span(), &format!("\"{}\"", Version::current()));
        Some(text)
    }
}

impl Config {
    /// The Python settings, when the repo uses Python.
    pub fn python(&self) -> Option<&Python> {
        self.python.as_ref().filter(|_| self.uses(Language::Python))
    }

    /// The TypeScript settings, when the repo uses TypeScript.
    pub fn typescript(&self) -> Option<&Typescript> {
        self.typescript.as_ref().filter(|_| self.uses(Language::Typescript))
    }

    /// The name of the program that the repo releases, when it has that feature.
    pub fn release(&self) -> Option<&Spanned<String>> {
        let releases = self.releases.as_ref().filter(|_| self.has(Feature::Releases));
        releases.map(|releases| &releases.binary)
    }

    pub fn uses(&self, language: Language) -> bool {
        self.languages.get_ref().contains(&language)
    }

    pub fn has(&self, feature: Feature) -> bool {
        let features = self.features.as_ref().map(Spanned::get_ref);
        features.is_some_and(|features| features.contains(&feature))
    }

    /// Names of the source files in the repo's languages, such as *.py.
    pub fn files(&self) -> Vec<&'static str> {
        let languages = self.languages.get_ref().iter();
        languages.flat_map(|language| language.files()).copied().collect()
    }

    /// The rules for the repo's languages, features, add-ons and Python version, without those that are off in the whole
    /// repo.
    pub fn active<'r>(&self, rules: &'r [Rule]) -> Vec<&'r Rule> {
        let is_checked = |part: &Enforcement| match part {
            Enforcement::Betterleaks => self.has(Feature::Secrets),
            Enforcement::Committed { .. } => self.has(Feature::Hooks) || self.has(Feature::Ci),
            _ => true,
        };
        let is_used = |rule: &Rule| {
            let mut languages = self.languages.get_ref().iter();
            if rule.is_shared() {
                rule.enforce.iter().all(is_checked)
            } else if rule.is_about_workflows() {
                self.has(Feature::Ci)
            } else {
                let is_added = self.addons.iter().any(|addon| addon.name() == rule.folder());
                is_added || languages.any(|language| language.name() == rule.folder())
            }
        };
        let is_too_new = |rule: &Rule| {
            let python = self.python().map(|python| python.version);
            python.is_some() && rule.since_python > python
        };
        let is_off = |rule: &Rule| self.exceptions_to(rule).any(|exception| exception.paths.is_none());
        let is_active = |rule: &&Rule| is_used(rule) && !is_too_new(rule) && !is_off(rule);
        rules.iter().filter(is_active).collect()
    }

    /// The parts of a rule that are not about a language the repo doesn't use.
    pub fn parts<'r>(&self, rule: &'r Rule) -> impl Iterator<Item = &'r Enforcement> {
        let is_used = |part: &&Enforcement| {
            let languages = part.languages();
            languages.is_empty() || languages.iter().any(|&language| self.uses(language))
        };
        rule.enforce.iter().filter(is_used)
    }

    /// The paths where a rule is off: those it always leaves alone, and those of its exceptions.
    pub fn excepted_paths<'a>(&'a self, rule: &'a Rule) -> impl Iterator<Item = &'a Glob> {
        let excepted = self
            .exceptions_to(rule)
            .filter_map(|exception| exception.paths.as_ref())
            .flat_map(Spanned::get_ref);
        // A shared rule also names the tests of languages that the repo doesn't use.
        let is_used = |glob: &&Glob| Language::of(glob.as_str()).is_none_or(|language| self.uses(language));
        rule.skip.iter().filter(is_used).chain(excepted)
    }

    /// Everything a tool that checks only this rule should skip: generated code too.
    pub fn skipped_paths<'a>(&'a self, rule: &'a Rule) -> impl Iterator<Item = &'a Glob> {
        self.exclude.iter().chain(self.excepted_paths(rule))
    }

    fn exceptions_to(&self, rule: &Rule) -> impl Iterator<Item = &Exception> {
        self.exceptions
            .iter()
            .filter(move |exception| *exception.rule.get_ref() == rule.id)
    }

    fn parse(text: &str, rules: &[Rule]) -> Result<Self, String> {
        let mut config: Self = toml::from_str(text).map_err(|error| match error.span() {
            Some(span) => problem(text, &(span, error.message().to_owned())),
            None => format!("{FILE}: {}", error.message()),
        })?;
        config.validate(rules).map_err(|mistake| problem(text, &mistake))?;
        if config.uses(Language::Go) {
            config.exclude.push(go_vendor());
        }
        Ok(config)
    }

    fn validate(&self, rules: &[Rule]) -> Result<(), Mistake> {
        let tables = [
            (Language::Python, self.python.is_some()),
            (Language::Typescript, self.typescript.is_some()),
        ];
        for (language, has_table) in tables {
            if self.uses(language) && !has_table {
                let name = language.name();
                return Err((self.languages.span(), format!("{name} needs a [{name}] table")));
            }
        }
        if let Some(features) = &self.features {
            refuse_idle_features(features.get_ref()).map_err(|problem| (features.span(), problem.to_owned()))?;
        }
        if let Some(features) = self.features.as_ref().filter(|_| self.has(Feature::Releases)) {
            if !self.uses(Language::Rust) {
                let message = "releases needs rust in languages, because stan only knows how to release a Rust program";
                return Err((features.span(), message.to_owned()));
            }
            if self.releases.is_none() {
                return Err((features.span(), "releases needs a [releases] table".to_owned()));
            }
        }
        self.exceptions
            .iter()
            .try_for_each(|exception| exception.validate(self, rules))
    }

    /// The part of a rule that has one setting for every file, when no other part can follow an exception for this path.
    fn fixed_part<'r>(&self, rule: &'r Rule, path: &Glob) -> Option<&'r Enforcement> {
        let mut parts: Vec<&Enforcement> = self.parts(rule).collect();
        if parts.is_empty() {
            parts.extend(&rule.enforce);
        }
        let language = Language::of(path.as_str());
        let follows = |part: &&Enforcement| {
            let languages = part.languages();
            // A folder can hold files of any language.
            let is_about = language.map_or(!languages.is_empty(), |language| languages.contains(&language));
            is_about && !part.is_the_same_everywhere()
        };
        if parts.iter().any(follows) {
            return None;
        }
        parts.into_iter().find(|part| part.is_the_same_everywhere())
    }

    /// Refuse a program that the repo doesn't build. Any other repo could use own_build to skip a check, and a release of
    /// a misspelled name would only fail on GitHub.
    fn validate_programs(&self, root: &Path) -> Result<(), Mistake> {
        let own = [("conga", &self.own_build.conga), ("stan", &self.own_build.stan)];
        let own = own
            .into_iter()
            .filter_map(|(program, command)| Some((program, command.as_ref()?.span())));
        let released = self.release().map(|binary| (binary.get_ref().as_str(), binary.span()));
        for (program, span) in own.chain(released) {
            if !cargo::builds(root, program).map_err(|problem| (span.clone(), problem))? {
                let message = format!("this repo's Cargo.toml doesn't build {program}");
                return Err((span, message));
            }
        }
        Ok(())
    }
}

impl Addon {
    /// The name in stan.toml, which is also the folder with the add-on's rules.
    fn name(self) -> &'static str {
        match self {
            Self::Docs => "docs",
            Self::Cli => "cli",
        }
    }
}

impl Language {
    pub const ALL: [Self; 4] = [Self::Python, Self::Typescript, Self::Go, Self::Rust];

    /// The language with a name, such as python.
    pub fn called(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|language| language.name() == name)
    }

    /// The language of the source files that a path or glob names. None for a folder, and for any other file.
    pub fn of(glob: &str) -> Option<Self> {
        let is_named = |name: &&str| glob.ends_with(name.trim_start_matches('*'));
        Self::ALL
            .into_iter()
            .find(|language| language.files().iter().any(is_named))
    }

    /// The name in stan.toml, which is also the folder with the language's rules.
    pub fn name(self) -> &'static str {
        match self {
            Self::Python => "python",
            Self::Typescript => "typescript",
            Self::Go => "go",
            Self::Rust => "rust",
        }
    }

    /// The name for people.
    pub fn title(self) -> &'static str {
        match self {
            Self::Python => "Python",
            Self::Typescript => "TypeScript",
            Self::Go => "Go",
            Self::Rust => "Rust",
        }
    }

    /// Names of its source files, such as *.py.
    pub fn files(self) -> &'static [&'static str] {
        match self {
            Self::Python => &["*.py", "*.pyi"],
            Self::Typescript => &["*.ts", "*.tsx", "*.mts", "*.cts"],
            Self::Go => &["*.go"],
            Self::Rust => &["*.rs"],
        }
    }

    /// What ast-grep calls the language. It reads files with JSX as a language of their own.
    pub fn grammars(self) -> &'static [&'static str] {
        match self {
            Self::Python => &["python"],
            Self::Typescript => &["typescript", "tsx"],
            Self::Go => &["go"],
            Self::Rust => &["rust"],
        }
    }
}

impl Exception {
    fn validate(&self, config: &Config, rules: &[Rule]) -> Result<(), Mistake> {
        let id = self.rule.get_ref();
        let Some(rule) = rules.iter().find(|rule| rule.id == *id) else {
            return Err((self.rule.span(), format!("no rule is called '{id}'")));
        };
        if let Some(paths) = &self.paths {
            if paths.get_ref().is_empty() {
                let message = "name at least one path, or leave out paths to cover the whole repo";
                return Err((paths.span(), message.to_owned()));
            }
            let mut ignored_by = paths.get_ref().iter().filter_map(|path| config.fixed_part(rule, path));
            if let Some(part) = ignored_by.next() {
                let why = format!("{} has the same settings for every file", part.tool());
                let message = format!("{why}; leave out paths to turn this rule off");
                return Err((paths.span(), message));
            }
        }
        if self.reason.get_ref().trim().is_empty() {
            return Err((self.reason.span(), "an exception needs a reason".to_owned()));
        }
        Ok(())
    }
}

/// The repo a directory is in, for a command that can't do anything without a stan.toml.
pub fn require(directory: &Path) -> Result<Repo, String> {
    find(directory)?.ok_or_else(|| "this repo has no stan.toml; stan init makes one".to_owned())
}

/// The repo a directory is in, or None when it has no stan.toml. The search stops at the git root.
pub fn find(directory: &Path) -> Result<Option<Repo>, String> {
    for candidate in directory.ancestors() {
        match fs::read_to_string(candidate.join(FILE)) {
            Ok(text) => {
                // A newer stan.toml may have keys this program doesn't know, and so may a newer rule. That is why the
                // version is checked before the rest.
                if let Ok(stamp) = toml::from_str::<Stamp>(&text) {
                    refuse_newer(&stamp.version).map_err(|mistake| problem(&text, &mistake))?;
                }
                let mut rules = rules::load()?;
                rules.extend(custom::load(candidate, &rules)?);
                rules.sort_by(|a, b| a.id.cmp(&b.id));
                let config = Config::parse(&text, &rules)?;
                custom::refuse_idle(&config, &rules)?;
                let programs = config.validate_programs(candidate);
                programs.map_err(|mistake| problem(&text, &mistake))?;
                return Ok(Some(Repo {
                    root: candidate.to_owned(),
                    config,
                    text,
                    rules,
                }));
            }
            Err(error) if error.kind() == io::ErrorKind::NotFound => {}
            Err(error) => return Err(format!("{FILE}: {error}")),
        }
        if candidate.join(".git").exists() {
            break;
        }
    }
    Ok(None)
}

/// Where Go keeps copies of other people's modules. Go skips the folder itself, and stan keeps every tool away from it in
/// a Go repo.
pub fn go_vendor() -> Glob {
    Glob::try_from("vendor/**".to_owned()).expect("the glob is valid")
}

/// Refuse a feature that does nothing without another one.
pub fn refuse_idle_features(features: &[Feature]) -> Result<(), &'static str> {
    let has = |feature| features.contains(&feature);
    if has(Feature::Secrets) && !has(Feature::Hooks) && !has(Feature::Ci) {
        return Err("secrets needs hooks or ci as well, because one of those runs the search");
    }
    Ok(())
}

fn problem(text: &str, (span, message): &Mistake) -> String {
    let line = text[..span.start].matches('\n').count() + 1;
    format!("{FILE}:{line}: {message}")
}

fn refuse_newer(version: &Spanned<Version>) -> Result<(), Mistake> {
    let (used, current) = (version.get_ref(), Version::current());
    if *used <= current {
        return Ok(());
    }
    let message = format!("this repo uses stan {used}, and this is the older {current}; update stan");
    Err((version.span(), message))
}
