+++
title = "Write no unsafe code"
tier = "core"
applies = ["**/*.rs"]

[[enforce]]
tool = "clippy"
forbid = ["unsafe_code"]
+++

In an `unsafe` block, the compiler no longer checks that memory is used
correctly, and a mistake there can show up anywhere. A library that many
projects use has had more eyes on such code than this repo will. No `#[allow]`
turns this rule off.

## Bad

```rust
//! Read notes.

/// Return the first note.
pub fn first(notes: &[String]) -> &String {
    unsafe { notes.get_unchecked(0) }
}
```

## Good

```rust
//! Read notes.

/// Return the first note, if there is one.
pub fn first(notes: &[String]) -> Option<&String> {
    notes.first()
}
```
