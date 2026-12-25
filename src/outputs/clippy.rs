//! `clippy.toml`: the limits of Clippy's lints. The lint command says which lints are on.

use toml::Table;

use crate::config::Config;
use crate::files::Output;
use crate::languages::OtherConfigs;
use crate::outputs::toml_file;
use crate::rules::{Enforcement, Rule};

/// Lint tells Clippy to look in the root. There, this name comes before the managed one.
pub const OTHER_CONFIGS: OtherConfigs = OtherConfigs {
    tool: "Clippy",
    has_managed: true,
    root: &[".clippy.toml"],
    below: &[],
};

pub fn output(config: &Config, rules: &[&Rule]) -> Output {
    let mut limits = Table::new();
    for part in rules.iter().flat_map(|rule| config.parts(rule)) {
        if let Enforcement::Clippy { settings, .. } = part {
            limits.extend(settings.clone());
        }
    }
    Output::File {
        path: "clippy.toml".to_owned(),
        text: (!limits.is_empty()).then(|| toml_file(&limits)),
    }
}

/// The options that turn on the lints of every rule. None when no rule needs Clippy.
pub fn lints(config: &Config, rules: &[&Rule]) -> Option<String> {
    let mut options = Vec::new();
    for part in rules.iter().flat_map(|rule| config.parts(rule)) {
        if let Enforcement::Clippy { deny, forbid, .. } = part {
            options.extend(deny.iter().map(|lint| format!("-D {lint}")));
            options.extend(forbid.iter().map(|lint| format!("-F {lint}")));
        }
    }
    (!options.is_empty()).then(|| options.join(" "))
}
