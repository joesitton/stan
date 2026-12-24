//! Rule files: what makes one invalid.

use stan::rules::Rule;

#[test]
fn a_mistake_in_a_header_is_reported_with_its_line_in_the_file() {
    let text = "+++\ntitle = \"Name things\"\ncolour = \"blue\"\n+++\n";
    let problem = Rule::parse("python/names", text).err().expect("the header is invalid");
    let message = "rules/python/names.md: TOML parse error at line 3, column 1\n";
    assert!(problem.starts_with(message), "{problem}");
}
