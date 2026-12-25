//! `stan explain`: print one rule, with its reason and examples.

use std::env;
use std::error::Error;
use std::io::{self, Write};
use std::process::ExitCode;

use clap::Args;
use serde::Serialize;

use crate::config;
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

#[derive(Serialize)]
struct JsonRule<'r> {
    id: &'r str,
    title: &'r str,
    tier: Tier,
    applies: &'r [String],
    tools: Vec<&'static str>,
    guide: String,
    reason: &'r str,
    /// What a reviewer has to answer.
    questions: Vec<&'r str>,
    bad: &'r [Example],
    good: &'r [Example],
}

pub fn run(options: &Options) -> Result<ExitCode, Box<dyn Error>> {
    let rules = rules::load()?;
    // Every command refuses a stan.toml with a mistake, even one that needs nothing from it.
    config::find(&env::current_dir()?, &rules)?;
    let rule = rules::find(&rules, &options.rule)?;
    if options.json {
        print_json(&JsonRule {
            id: &rule.id,
            title: &rule.title,
            tier: rule.tier,
            applies: &rule.applies,
            tools: rules::tools(rule.enforce.iter()),
            guide: rule.guide(),
            reason: &rule.reason,
            questions: questions(rule).collect(),
            bad: &rule.bad,
            good: &rule.good,
        })?;
    } else {
        print(|out| write_text(out, rule))?;
    }
    Ok(ExitCode::SUCCESS)
}

fn questions(rule: &Rule) -> impl Iterator<Item = &str> {
    rule.enforce.iter().filter_map(Enforcement::question)
}

fn write_text(out: &mut dyn Write, rule: &Rule) -> io::Result<()> {
    let tier = badge(&format!("{} rule", rule.tier.name()), Tone::Info);
    writeln!(out, "{tier}  {}\n\n{}", rule.title, indented(&rule.reason))?;
    for question in questions(rule) {
        writeln!(out, "{}", indented(&format!("A reviewer asks: {question}")))?;
    }
    write_examples(out, &badge("bad", Tone::Bad), &rule.bad)?;
    write_examples(out, &badge("good", Tone::Good), &rule.good)?;
    let tools = rules::tools(rule.enforce.iter()).join(", ");
    let footer = format!("{}, {tools}, {}", rule.id, rule.guide());
    writeln!(out, "{}", muted(&footer))
}

fn write_examples(out: &mut dyn Write, label: &str, examples: &[Example]) -> io::Result<()> {
    writeln!(out, "{label}\n")?;
    for example in examples {
        writeln!(out, "{}", indented(&example.code))?;
    }
    Ok(())
}
