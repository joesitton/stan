//! The rules built into stan: one Markdown file per rule, read into typed data.

use include_dir::{Dir, File, include_dir};
use serde::{Deserialize, Serialize};
use toml::Table;

use crate::config::Language;
use crate::values::{Glob, PythonVersion};

static FILES: Dir = include_dir!("$CARGO_MANIFEST_DIR/rules");

/// The folder with the rules for more than one language.
const SHARED: &str = "shared";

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
    Ruff {
        /// Codes such as B904, or families such as B.
        codes: Vec<String>,
    },
    RuffFormat,
    Ty,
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
    skip: Vec<Glob>,
    since_python: Option<PythonVersion>,
    enforce: Vec<Enforcement>,
}

impl Rule {
    /// Read a rule file. An error names the file.
    pub fn parse(id: &str, text: &str) -> Result<Self, String> {
        let fail = |problem: &str| format!("rules/{id}.md: {problem}");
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
        Ok(Self {
            id: id.to_owned(),
            title: header.title,
            tier: header.tier,
            applies: header.applies,
            skip: header.skip,
            since_python: header.since_python,
            enforce: header.enforce,
            reason: reason.trim().to_owned(),
            bad: examples(bad)?,
            good: examples(good)?,
        })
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

    /// The id ast-grep reports the rule under. It refuses one id in two languages, and a shared rule can have a part for
    /// each.
    pub fn ast_grep_id(&self, language: Option<Language>) -> String {
        match language {
            Some(language) => format!("{}-{}", self.name(), language.name()),
            None => self.name().to_owned(),
        }
    }

    /// The style guide page that shows the rule.
    pub fn guide(&self) -> String {
        format!("docs/style/{}.md", self.folder())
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
            Self::AstGrep { .. } => "ast-grep",
            Self::Complexipy { .. } => "complexipy",
            Self::Conga => "conga",
            Self::GitGrep { .. } => "git-grep",
            Self::Ruff { .. } => "ruff",
            Self::RuffFormat => "ruff-format",
            Self::Ty => "ty",
        }
    }

    /// The language that this part of a shared rule is about. None when it doesn't name one.
    pub fn language(&self) -> Option<Language> {
        match self {
            Self::AstGrep { language, .. } | Self::GitGrep { language, .. } => *language,
            _ => None,
        }
    }

    /// The codes Ruff reports the rule under.
    pub fn codes(&self) -> &[String] {
        match self {
            Self::Ruff { codes } => codes,
            _ => &[],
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

/// Whether a code or family includes a code. The letters must match in full, so E does not cover ERA001.
pub fn covers(known: &str, code: &str) -> bool {
    let letters = |code: &str| code.trim_end_matches(|c: char| c.is_ascii_digit()).len();
    letters(known) == letters(code) && code.starts_with(known)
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
    let codes = |rule: &'r Rule| {
        rule.enforce
            .iter()
            .flat_map(Enforcement::codes)
            .map(move |known| (known, rule))
    };
    rules
        .iter()
        .flat_map(codes)
        .filter(|(known, _)| covers(known, code))
        .max_by_key(|(known, _)| known.len())
        .map(|(_, rule)| rule)
}
