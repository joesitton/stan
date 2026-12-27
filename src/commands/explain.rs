//! `stan explain`: print one rule, with its reason and examples.

use std::env;
use std::error::Error;
use std::io::{self, Write};
use std::process::ExitCode;

use clap::Args;
use serde::Serialize;

use crate::config::{self, Config, Language};
use crate::report::{Tone, badge, indented, muted, print, print_json};
use crate::rules::{self, Enforcement, Example, Rule, Tier};

#[derive(Args)]
pub struct Options {
    /// A rule, such as python/structured-concurrency, or a tool's code, such as B904
    rule: String,
    /// Print JSON
    #[arg(long)]
    json: bool,
}

/// What to say about a rule. In a repo, that is only what is about its languages.
#[derive(Serialize)]
struct Explanation<'r> {
    id: &'r str,
    title: &'r str,
    tier: Tier,
    applies: &'r [String],
    tools: Vec<&'static str>,
    reason: &'r str,
    /// What a reviewer has to answer.
    questions: Vec<&'r str>,
    bad: Vec<&'r Example>,
    good: Vec<&'r Example>,
}

impl<'r> Explanation<'r> {
    fn new(rule: &'r Rule, config: Option<&Config>) -> Self {
        let own: Vec<&Enforcement> = config.map_or_else(Vec::new, |config| config.parts(rule).collect());
        // Someone can also ask about a rule for a language that the repo doesn't use.
        let parts = if own.is_empty() {
            rule.enforce.iter().collect()
        } else {
            own
        };
        Self {
            id: &rule.id,
            title: &rule.title,
            tier: rule.tier,
            applies: &rule.applies,
            tools: rules::tools(parts.iter().copied()),
            reason: &rule.reason,
            questions: parts.iter().filter_map(|part| part.question()).collect(),
            bad: shown(config, &rule.bad),
            good: shown(config, &rule.good),
        }
    }
}

pub fn run(options: &Options) -> Result<ExitCode, Box<dyn Error>> {
    let (rules, config) = match config::find(&env::current_dir()?)? {
        Some(repo) => (repo.rules, Some(repo.config)),
        None => (rules::load()?, None),
    };
    let explanation = Explanation::new(rules::find(&rules, &options.rule)?, config.as_ref());
    if options.json {
        print_json(&explanation)?;
    } else {
        print(|out| write_text(out, &explanation))?;
    }
    Ok(ExitCode::SUCCESS)
}

/// The examples without those in a language that the repo doesn't use, or all of them when nothing else is left.
fn shown<'r>(config: Option<&Config>, examples: &'r [Example]) -> Vec<&'r Example> {
    let is_foreign = |example: &Example| {
        let language = Language::called(&example.language);
        language.is_some_and(|language| config.is_some_and(|config| !config.uses(language)))
    };
    let own: Vec<&Example> = examples.iter().filter(|example| !is_foreign(example)).collect();
    if own.is_empty() { examples.iter().collect() } else { own }
}

fn write_text(out: &mut dyn Write, rule: &Explanation) -> io::Result<()> {
    let tier = badge(&format!("{} rule", rule.tier.name()), Tone::Info);
    writeln!(out, "{tier}  {}\n\n{}", rule.title, indented(rule.reason))?;
    for question in &rule.questions {
        writeln!(out, "{}", indented(&format!("A reviewer asks: {question}")))?;
    }
    write_examples(out, &badge("bad", Tone::Bad), &rule.bad)?;
    write_examples(out, &badge("good", Tone::Good), &rule.good)?;
    writeln!(out, "{}", muted(&format!("{}, {}", rule.id, rule.tools.join(", "))))
}

fn write_examples(out: &mut dyn Write, label: &str, examples: &[&Example]) -> io::Result<()> {
    writeln!(out, "{label}\n")?;
    for example in examples {
        writeln!(out, "{}", indented(&example.code))?;
    }
    Ok(())
}
