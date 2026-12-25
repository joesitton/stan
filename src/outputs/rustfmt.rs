//! `rustfmt.toml`: how Rust is formatted.

use std::collections::BTreeMap;

use crate::files::Output;
use crate::outputs::toml_file;
use crate::rules::{Enforcement, Rule, enforced};

pub const PATH: &str = "rustfmt.toml";

pub fn output(rules: &[&Rule]) -> Output {
    Output::File {
        path: PATH.to_owned(),
        text: is_used(rules).then(|| toml_file(&BTreeMap::from([("max_width", 120)]))),
    }
}

/// Whether a rule needs rustfmt.
pub fn is_used(rules: &[&Rule]) -> bool {
    enforced(rules, |part| matches!(part, Enforcement::Rustfmt).then_some(())).is_some()
}
