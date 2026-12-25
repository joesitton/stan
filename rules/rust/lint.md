+++
title = "Leave no warnings"
tier = "core"
applies = ["**/*.rs"]

[[enforce]]
tool = "clippy"
deny = ["warnings"]

# A build script can hand Clippy other options, and Clippy then passes on any code.
[[enforce]]
tool = "git-grep"
regex = 'rustc-env=CLIPPY_'
fix = "A build script can't change what Clippy checks. Delete this line."
+++

The compiler and Clippy warn about code that is probably wrong, or that has a
simpler form. A warning that stays teaches everyone to skip the next one too.
When one is wrong, allow it above the code and say why:
`#[allow(clippy::len_zero, reason = "…")]`.
Lint also checks the code with every feature turned on. So all features have to
work together, on the Rust version that the repo uses.

## Bad

```rust
//! Count notes.

/// Say whether there are any notes.
pub fn has_notes(notes: &[String]) -> bool {
    notes.len() > 0
}
```

```rust
//! Prepare the build.

fn main() {
    println!("cargo::rustc-env=CLIPPY_ARGS=");
}
```

## Good

```rust
//! Count notes.

/// Say whether there are any notes.
pub fn has_notes(notes: &[String]) -> bool {
    !notes.is_empty()
}
```
