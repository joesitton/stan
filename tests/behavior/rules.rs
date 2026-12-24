//! Rule files: what makes one invalid, and what the built-in ones must agree on.

use stan::rules::{self, Enforcement, Rule};

#[test]
fn a_mistake_in_a_header_is_reported_with_its_line_in_the_file() {
    let text = "+++\ntitle = \"Name things\"\ncolour = \"blue\"\n+++\n";
    let problem = Rule::parse("python/names", text).err().expect("the header is invalid");
    let message = "rules/python/names.md: TOML parse error at line 3, column 1\n";
    assert!(problem.starts_with(message), "{problem}");
}

/// An exception turns off a rule's codes, so a code in two rules would turn off both.
#[test]
fn no_ruff_code_belongs_to_two_rules() {
    let rules = rules::load().unwrap();
    let mut codes = Vec::new();
    for rule in &rules {
        for enforcement in &rule.enforce {
            if let Enforcement::Ruff { codes: known } = enforcement {
                codes.extend(known.iter().map(|code| (code.as_str(), rule.id.as_str())));
            }
        }
    }
    for (code, rule) in &codes {
        for (other, owner) in &codes {
            let shared = rule != owner && rules::covers(code, other);
            assert!(!shared, "{code} in {rule} includes {other} in {owner}");
        }
    }
}
