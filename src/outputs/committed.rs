//! `committed.toml`: the form of a commit message, and of a pull request's title.

use toml::Table;

use crate::files::Output;
use crate::outputs::toml_file;
use crate::rules::{Enforcement, Rule, enforced};

pub const TOOL: (&str, &str) = ("committed", "1.1.12");

pub fn output(rules: &[&Rule]) -> Output {
    Output::File {
        path: "committed.toml".to_owned(),
        text: rule(rules).map(toml_file),
    }
}

/// The settings of the rule about commit messages. None when it is off.
pub fn rule<'r>(rules: &[&'r Rule]) -> Option<&'r Table> {
    let committed = enforced(rules, |part| match part {
        Enforcement::Committed { settings } => Some(settings),
        _ => None,
    });
    committed.map(|(_, settings)| settings)
}
