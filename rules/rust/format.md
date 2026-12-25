+++
title = "Let rustfmt decide the layout"
tier = "core"
applies = ["**/*.rs"]

[[enforce]]
tool = "rustfmt"
+++

Nobody has to think about layout, and a diff shows only what changed.
`mise run format` does all of it. rustfmt doesn't read `stan.toml`, so generated
code needs `#[rustfmt::skip] // generated` above its `mod` line. Add the file to
`exclude` in `stan.toml` too, because the type check can't follow that line. In
other code, put the attribute on the items in the file, not on the `mod` line.

## Bad

```rust
//! Join notes.

/// Put notes on one line.
pub fn join(notes: &[String]) -> String {
  notes.join( " " )
}
```

## Good

```rust
//! Join notes.

/// Put notes on one line.
pub fn join(notes: &[String]) -> String {
    notes.join(" ")
}
```
