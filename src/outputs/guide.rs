//! `docs/style/`: the style guide, with one page for each folder of rules.

use std::collections::BTreeSet;

use crate::config::{Config, Language};
use crate::files::{MARK, Output};
use crate::rules::{self, Enforcement, Example, Rule, Tier};

/// `active` holds the rules for the repo. The others only say which pages it no longer needs.
pub fn outputs(config: &Config, rules: &[Rule], active: &[&Rule]) -> Vec<Output> {
    let folders: BTreeSet<&str> = rules.iter().map(Rule::folder).collect();
    let output = |folder: &str| {
        // A shared rule can be about other languages than the repo's.
        let is_own = |rule: &&&Rule| rule.folder() == folder && config.parts(rule).next().is_some();
        let sections: Vec<String> = active.iter().filter(is_own).map(|rule| section(config, rule)).collect();
        Output::File {
            path: rules::guide_page(folder),
            text: (!sections.is_empty())
                .then(|| format!("<!-- {MARK} -->\n\n# {}\n{}", title(folder), sections.concat())),
        }
    };
    folders.into_iter().map(output).collect()
}

fn section(config: &Config, rule: &Rule) -> String {
    let tier = match rule.tier {
        Tier::Core => "Core rule",
        Tier::Guideline => "Guideline",
    };
    let tools = rules::tools(config.parts(rule))
        .join(", ")
        .replace("reviewer", "a reviewer");
    let mut text = format!(
        "\n## {}\n\n**{}**\n\n{tier}, checked by {tools}.\n\n{}\n",
        rule.name(),
        rule.title,
        rule.reason
    );
    for question in config.parts(rule).filter_map(Enforcement::question) {
        text += &format!("\nA reviewer asks: {question}\n");
    }
    for (label, examples) in [("Bad", &rule.bad), ("Good", &rule.good)] {
        text += &format!("\n{label}:\n");
        for Example { language, code } in shown(config, examples) {
            text += &format!("\n```{language}\n{code}```\n");
        }
    }
    text
}

fn title(folder: &str) -> &str {
    match folder {
        "cli" => "Command line tools",
        "docs" => "Documentation",
        "github" => "GitHub workflows",
        "go" => "Go",
        "python" => "Python",
        "shared" => "Every language",
        "typescript" => "TypeScript",
        folder => folder,
    }
}

/// The examples without those in a language that the repo doesn't use, or all of them when nothing else is left.
fn shown<'r>(config: &Config, examples: &'r [Example]) -> Vec<&'r Example> {
    let is_foreign = |example: &Example| {
        let language = Language::ALL
            .into_iter()
            .find(|language| language.name() == example.language);
        language.is_some_and(|language| !config.uses(language))
    };
    let own: Vec<&Example> = examples.iter().filter(|example| !is_foreign(example)).collect();
    if own.is_empty() { examples.iter().collect() } else { own }
}
