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
            tools: tools(rule),
            guide: rule.guide(),
            reason: &rule.reason,
            bad: &rule.bad,
            good: &rule.good,
        })?;
    } else {
        print(|out| write_text(out, rule))?;
    }
    Ok(ExitCode::SUCCESS)
}

/// Each tool once, although a shared rule can use it for several languages.
fn tools(rule: &Rule) -> Vec<&'static str> {
    let mut tools = Vec::new();
    for tool in rule.enforce.iter().map(Enforcement::tool) {
        if !tools.contains(&tool) {
            tools.push(tool);
        }
    }
    tools
}

fn write_text(out: &mut dyn Write, rule: &Rule) -> io::Result<()> {
    let tier = badge(&format!("{} rule", rule.tier.name()), Tone::Info);
    writeln!(out, "{tier}  {}\n\n{}", rule.title, indented(&rule.reason))?;
    write_examples(out, &badge("bad", Tone::Bad), &rule.bad)?;
    write_examples(out, &badge("good", Tone::Good), &rule.good)?;
    let footer = format!("{}, {}, {}", rule.id, tools(rule).join(", "), rule.guide());
    writeln!(out, "{}", muted(&footer))
}

fn write_examples(out: &mut dyn Write, label: &str, examples: &[Example]) -> io::Result<()> {
    writeln!(out, "{label}\n")?;
    for example in examples {
        writeln!(out, "{}", indented(&example.code))?;
    }
    Ok(())
}
