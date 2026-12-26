//! The rules built into stan: one Markdown file per rule, read into typed data.

use include_dir::{Dir, File, include_dir};
use serde::{Deserialize, Serialize};
use toml::Table;

use crate::config::Language;
use crate::values::{Glob, PythonVersion};

static FILES: Dir = include_dir!("$CARGO_MANIFEST_DIR/rules");

/// The folder of a repo with the style guide.
pub const GUIDE: &str = "docs/style/";

/// The folder with the rules for more than one language.
const SHARED: &str = "shared";
/// The folder with the rules for GitHub workflows.
const GITHUB: &str = "github";

pub struct Rule {
    /// The folder and file name, such as python/pathlib.
    pub id: String,
    pub title: String,
    pub tier: Tier,
    /// Globs of the files the rule is about.
    pub applies: Vec<String>,
    /// Files the rule leaves alone, such as tests.
    pub skip: Vec<Glob>,
    /// The first Python version that has what the rule asks for.
    pub since_python: Option<PythonVersion>,
    pub enforce: Vec<Enforcement>,
    pub reason: String,
    pub bad: Vec<Example>,
    pub good: Vec<Example>,
    /// Whether the rule is in the repo's .stan folder, and not in stan itself.
    pub is_custom: bool,
}

#[derive(Clone, Copy, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Tier {
    Core,
    Guideline,
}

/// How a rule is checked.
#[derive(Deserialize)]
#[serde(tag = "tool", rename_all = "kebab-case", deny_unknown_fields)]
pub enum Enforcement {
    /// Everything that actionlint reports.
    Actionlint,
    AstGrep {
        /// Only shared rules name it. The other ones are about the language their folder is named after.
        language: Option<Language>,
        /// What to report, in ast-grep's own format.
        rule: Table,
        /// Rules that `rule` refers to by name.
        #[serde(default)]
        utils: Table,
        /// What to do instead, shown when the rule fails.
        fix: String,
    },
    /// Every secret that betterleaks knows.
    Betterleaks,
    Biome {
        /// Names with their group, such as suspicious/noExplicitAny.
        rules: Vec<String>,
        /// Biome's own options for these rules.
        #[serde(default)]
        options: Table,
    },
    /// Biome's formatter, which also sorts the imports.
    BiomeFormat,
    /// Every rule that Biome recommends.
    BiomeRecommended {
        /// The ones to leave out, named with their group.
        except: Vec<String>,
    },
    Clippy {
        /// Lints that fail, unless the code allows one with a reason. Such as clippy::cognitive_complexity, or warnings
        /// for everything that is a warning by default.
        #[serde(default)]
        deny: Vec<String>,
        /// Lints that the code can't allow.
        #[serde(default)]
        forbid: Vec<String>,
        /// Clippy's own options for these lints.
        #[serde(default)]
        settings: Table,
    },
    /// The form of a commit message.
    Committed {
        /// Its own options.
        settings: Table,
    },
    Complexipy {
        /// The highest cognitive complexity a function may have.
        max: u16,
    },
    Conga,
    /// For text that no other tool can report.
    GitGrep {
        /// Only shared rules name it, as for ast-grep.
        language: Option<Language>,
        /// What no file may contain.
        regex: String,
        /// What to do instead, shown when the rule fails.
        fix: String,
    },
    GolangciFormat {
        /// Formatters that golangci-lint runs, such as gofumpt.
        formatters: Vec<String>,
        /// Their own options, by name.
        #[serde(default)]
        settings: Table,
    },
    GolangciLint {
        /// Names such as errcheck.
        linters: Vec<String>,
        /// Their own options, by name.
        #[serde(default)]
        settings: Table,
    },
    /// For what no tool can check. A person or an agent answers a question about the change.
    Reviewer {
        /// The languages without a tool for the rule. Without any, the question is about every file of the rule.
        #[serde(default)]
        languages: Vec<Language>,
        /// The answer is yes when the rule is kept.
        question: String,
    },
    Ruff {
        /// Codes such as B904, or families such as B.
        codes: Vec<String>,
    },
    RuffFormat,
    Rustfmt,
    Tsc {
        /// The compiler options that a repo has to keep.
        options: Table,
    },
    Ty,
    Zizmor {
        /// Names such as unpinned-uses.
        audits: Vec<String>,
    },
}

#[derive(Serialize)]
pub struct Example {
    pub language: String,
    pub code: String,
}

/// The TOML at the top of a rule file.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Header {
    title: String,
    tier: Tier,
    applies: Vec<String>,
    #[serde(default)]
    skip: Vec<String>,
    since_python: Option<PythonVersion>,
    enforce: Vec<Enforcement>,
}

impl Rule {
    /// Read a rule of stan's own. An error names the file.
    pub fn parse(id: &str, text: &str) -> Result<Self, String> {
        Self::read(id, text, false)
    }

    /// Read a rule from the repo's .stan folder. It leaves alone the pages that show its bad examples.
    pub fn custom(id: &str, text: &str) -> Result<Self, String> {
        let mut rule = Self::read(id, text, true)?;
        for folder in [".stan/", GUIDE] {
            rule.skip.push(Glob::try_from(format!("{folder}**"))?);
        }
        Ok(rule)
    }

    /// The file that holds the rule.
    pub fn path(&self) -> String {
        path(&self.id, self.is_custom)
    }

    /// The first part of the id, such as python.
    pub fn folder(&self) -> &str {
        self.id.split('/').next().unwrap_or_default()
    }

    /// The id without its folder.
    pub fn name(&self) -> &str {
        self.id.rsplit('/').next().unwrap_or_default()
    }

    /// Whether the rule is about more than one language.
    pub fn is_shared(&self) -> bool {
        self.folder() == SHARED
    }

    pub fn is_about_workflows(&self) -> bool {
        self.folder() == GITHUB
    }

    /// The name of one part. A shared rule can have a part for each language, such as suppression-reason-python.
    pub fn part_name(&self, language: Option<Language>) -> String {
        match language {
            Some(language) => format!("{}-{}", self.name(), language.name()),
            None => self.name().to_owned(),
        }
    }

    /// The ids ast-grep reports a part under, each with its grammar. ast-grep refuses one id in two grammars.
    pub fn ast_grep_ids(&self, language: Option<Language>) -> Vec<(String, &str)> {
        let own = Language::called(self.folder());
        let grammars = language.or(own).map_or(&[][..], Language::grammars);
        // A rule about JSX is an error in the grammar without it. So a grammar only gets the rule when a glob needs it.
        let globs = self.globs(language);
        let is_read =
            |glob: &&str, grammar: &str| Language::of(glob).is_none() || (grammar == "tsx") == glob.ends_with(".tsx");
        let is_needed = |grammar: &&&str| globs.iter().any(|glob| is_read(glob, grammar));
        // The folder already says the language, so only a second grammar needs its name in the id.
        let id = |index: usize, grammar: &str| match index {
            0 if language.is_none() => self.name().to_owned(),
            _ => format!("{}-{grammar}", self.name()),
        };
        let needed = grammars.iter().filter(is_needed).enumerate();
        needed.map(|(index, &grammar)| (id(index, grammar), grammar)).collect()
    }

    /// Every name that a tool or mise knows the rule by.
    pub fn names(&self) -> Vec<String> {
        let mut names = vec![self.name().to_owned()];
        for part in &self.enforce {
            match part {
                Enforcement::AstGrep { language, .. } => {
                    names.extend(self.ast_grep_ids(*language).into_iter().map(|(id, _)| id));
                }
                Enforcement::GitGrep { language, .. } => names.push(self.part_name(*language)),
                _ => {}
            }
        }
        names
    }

    /// The globs that a part is about: those for the files of its language.
    pub fn globs(&self, language: Option<Language>) -> Vec<&str> {
        let is_about = |glob: &&str| language.is_none() || Language::of(glob) == language;
        self.applies.iter().map(String::as_str).filter(is_about).collect()
    }

    /// The style guide page that shows the rule.
    pub fn guide(&self) -> String {
        guide_page(self.folder())
    }

    fn read(id: &str, text: &str, is_custom: bool) -> Result<Self, String> {
        let fail = |problem: &str| format!("{}: {problem}", path(id, is_custom));
        // The header keeps the line break after the first +++, so that TOML counts lines from the top of the file.
        let (header, body) = text
            .strip_prefix("+++")
            .filter(|rest| rest.starts_with('\n'))
            .and_then(|rest| rest.split_once("\n+++\n"))
            .ok_or_else(|| fail("must start with a header between two +++ lines"))?;
        let header: Header = toml::from_str(header).map_err(|error| fail(error.to_string().trim_end()))?;
        let (reason, rest) = body
            .split_once("\n## Bad\n")
            .ok_or_else(|| fail("needs a '## Bad' section"))?;
        let (bad, good) = rest
            .split_once("\n## Good\n")
            .ok_or_else(|| fail("needs a '## Good' section after '## Bad'"))?;
        let examples = |section| examples(section).ok_or_else(|| fail("needs only code blocks under Bad and Good"));
        let skip: Result<_, String> = header.skip.into_iter().map(Glob::in_rule).collect();
        Ok(Self {
            id: id.to_owned(),
            title: header.title,
            tier: header.tier,
            applies: header.applies,
            skip: skip.map_err(|problem| fail(&problem))?,
            since_python: header.since_python,
            enforce: header.enforce,
            reason: reason.trim().to_owned(),
            bad: examples(bad)?,
            good: examples(good)?,
            is_custom,
        })
    }
}

impl Tier {
    pub fn name(self) -> &'static str {
        match self {
            Self::Core => "core",
            Self::Guideline => "guideline",
        }
    }
}

impl Enforcement {
    pub fn tool(&self) -> &'static str {
        match self {
            Self::Actionlint => "actionlint",
            Self::AstGrep { .. } => "ast-grep",
            Self::Betterleaks => "betterleaks",
            Self::Biome { .. } | Self::BiomeFormat | Self::BiomeRecommended { .. } => "biome",
            Self::Clippy { .. } => "clippy",
            Self::Committed { .. } => "committed",
            Self::Complexipy { .. } => "complexipy",
            Self::Conga => "conga",
            Self::GitGrep { .. } => "git-grep",
            Self::GolangciFormat { .. } => "golangci-format",
            Self::GolangciLint { .. } => "golangci-lint",
            Self::Reviewer { .. } => "reviewer",
            Self::Ruff { .. } => "ruff",
            Self::RuffFormat => "ruff-format",
            Self::Rustfmt => "rustfmt",
            Self::Tsc { .. } => "tsc",
            Self::Ty => "ty",
            Self::Zizmor { .. } => "zizmor",
        }
    }

    /// Whether the tool can't treat some files differently.
    pub fn is_the_same_everywhere(&self) -> bool {
        matches!(
            self,
            Self::Actionlint
                | Self::Clippy { .. }
                | Self::Committed { .. }
                | Self::Rustfmt
                | Self::Tsc { .. }
                | Self::Zizmor { .. }
        )
    }

    /// The languages that this part is about. Empty when it is about no language, or about several and doesn't name them.
    pub fn languages(&self) -> &[Language] {
        match self {
            Self::AstGrep { language, .. } | Self::GitGrep { language, .. } => language.as_slice(),
            Self::Reviewer { languages, .. } => languages,
            Self::Biome { .. } | Self::BiomeFormat | Self::BiomeRecommended { .. } | Self::Tsc { .. } => {
                &[Language::Typescript]
            }
            Self::Complexipy { .. } | Self::Ruff { .. } | Self::RuffFormat | Self::Ty => &[Language::Python],
            Self::GolangciFormat { .. } | Self::GolangciLint { .. } => &[Language::Go],
            Self::Clippy { .. } | Self::Rustfmt => &[Language::Rust],
            Self::Actionlint | Self::Betterleaks | Self::Committed { .. } | Self::Conga | Self::Zizmor { .. } => &[],
        }
    }

    /// The codes Ruff reports the rule under.
    pub fn codes(&self) -> &[String] {
        match self {
            Self::Ruff { codes } => codes,
            _ => &[],
        }
    }

    /// What a reviewer has to answer.
    pub fn question(&self) -> Option<&str> {
        match self {
            Self::Reviewer { question, .. } => Some(question),
            _ => None,
        }
    }

    /// How exactly this part names a code that its tool reports. None when the part isn't about it.
    fn precision(&self, code: &str) -> Option<usize> {
        let biome_rule = code.strip_prefix("lint/");
        match self {
            Self::Biome { rules, .. } => rules.iter().find(|rule| biome_rule == Some(rule)).map(String::len),
            Self::BiomeRecommended { except } => {
                let is_left_out = |rule: &str| except.iter().any(|name| name == rule);
                biome_rule.filter(|rule| !is_left_out(rule)).map(|_| 0)
            }
            Self::Clippy { deny, forbid, .. } => {
                // Clippy also prints names with dashes, as its options accept them.
                let lint = code.replace('-', "_");
                let named = deny.iter().chain(forbid).find(|name| **name == lint).map(String::len);
                let is_warning = lint.starts_with("clippy::") && deny.iter().any(|name| name == "warnings");
                named.or(is_warning.then_some(0))
            }
            Self::GolangciFormat { formatters: names, .. }
            | Self::GolangciLint { linters: names, .. }
            | Self::Zizmor { audits: names } => names.iter().find(|name| *name == code).map(String::len),
            Self::Ruff { codes } => {
                let known = codes.iter().filter(|known| covers(known, code));
                known.map(String::len).max()
            }
            _ => None,
        }
    }
}

/// Every built-in rule, sorted by id.
pub fn load() -> Result<Vec<Rule>, String> {
    let mut rules = Vec::new();
    // A local build also embeds files that git ignores, such as .DS_Store.
    let is_rule = |file: &&File| file.path().extension().is_some_and(|extension| extension == "md");
    for file in FILES.dirs().flat_map(Dir::files).filter(is_rule) {
        let id = file.path().with_extension("").display().to_string();
        let text = file
            .contents_utf8()
            .ok_or_else(|| format!("rules/{id}.md: is not UTF-8"))?;
        rules.push(Rule::parse(&id, text)?);
    }
    rules.sort_by(|a, b| a.id.cmp(&b.id));
    Ok(rules)
}

/// The first rule with a certain kind of enforcement, and what `pick` takes from it.
pub fn enforced<'r, T>(rules: &[&'r Rule], pick: impl Fn(&'r Enforcement) -> Option<T>) -> Option<(&'r Rule, T)> {
    let picked = |&rule: &&'r Rule| Some((rule, rule.enforce.iter().find_map(&pick)?));
    rules.iter().find_map(picked)
}

/// The rule with an id, a name without its folder, or a tool's code.
pub fn find<'r>(rules: &'r [Rule], name: &str) -> Result<&'r Rule, String> {
    if let Some(rule) = rules.iter().find(|rule| rule.id == name) {
        return Ok(rule);
    }
    let named: Vec<&Rule> = rules.iter().filter(|rule| rule.name() == name).collect();
    match named[..] {
        [rule] => Ok(rule),
        [] => find_by_code(rules, name).ok_or_else(|| format!("no rule or tool code is called '{name}'")),
        _ => {
            let ids: Vec<&str> = named.iter().map(|rule| rule.id.as_str()).collect();
            Err(format!("several rules are called '{name}': {}", ids.join(", ")))
        }
    }
}

/// The name of each tool once, although a shared rule can use it for several languages.
pub fn tools<'r>(parts: impl Iterator<Item = &'r Enforcement>) -> Vec<&'static str> {
    let mut tools = Vec::new();
    for tool in parts.map(Enforcement::tool) {
        if !tools.contains(&tool) {
            tools.push(tool);
        }
    }
    tools
}

/// The style guide page for a folder of rules.
pub fn guide_page(folder: &str) -> String {
    format!("{GUIDE}{folder}.md")
}

/// Whether a code or family includes a code. The letters must match in full, so E does not cover ERA001.
pub fn covers(known: &str, code: &str) -> bool {
    let letters = |code: &str| code.trim_end_matches(|c: char| c.is_ascii_digit()).len();
    letters(known) == letters(code) && code.starts_with(known)
}

fn path(id: &str, is_custom: bool) -> String {
    let folder = if is_custom { ".stan" } else { "rules" };
    format!("{folder}/{id}.md")
}

/// The code blocks of a section, or None when it holds anything else or nothing at all.
fn examples(section: &str) -> Option<Vec<Example>> {
    let mut examples = Vec::new();
    let mut lines = section.lines();
    while let Some(line) = lines.next() {
        if line.is_empty() {
            continue;
        }
        let language = line.strip_prefix("```")?.to_owned();
        let mut code = String::new();
        loop {
            match lines.next()? {
                "```" => break,
                line => code.extend([line, "\n"]),
            }
        }
        examples.push(Example { language, code });
    }
    (!examples.is_empty()).then_some(examples)
}

/// The rule that names the code most exactly: B904 itself wins over the B family.
fn find_by_code<'r>(rules: &'r [Rule], code: &str) -> Option<&'r Rule> {
    let precision = |rule: &Rule| rule.enforce.iter().filter_map(|part| part.precision(code)).max();
    let known = rules.iter().filter_map(|rule| Some((precision(rule)?, rule)));
    known.max_by_key(|(precision, _)| *precision).map(|(_, rule)| rule)
}
