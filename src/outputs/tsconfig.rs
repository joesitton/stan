//! `tsconfig.stan.json`: the compiler options that the repo's own `tsconfig.json` extends.

use toml::Table;

use crate::files::Output;
use crate::outputs::json_file;
use crate::rules::{Enforcement, Rule, enforced};

pub const PATH: &str = "tsconfig.stan.json";

pub fn output(rules: &[&Rule]) -> Output {
    let text = options(rules).map(|options| json_file(&serde_json::json!({ "compilerOptions": options })));
    Output::File {
        path: PATH.to_owned(),
        text,
    }
}

/// The compiler options that the repo has to keep. None when no rule asks for any.
pub fn options<'r>(rules: &[&'r Rule]) -> Option<&'r Table> {
    let tsc = enforced(rules, |part| match part {
        Enforcement::Tsc { options } => Some(options),
        _ => None,
    });
    tsc.map(|(_, options)| options)
}
