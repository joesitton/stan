+++
title = "Start each file with what it is for"
tier = "core"
applies = ["**/*.py", "**/*.ts", "**/*.tsx", "**/*.mts", "**/*.cts", "**/*.go", "**/*.rs"]
skip = [
    "**/tests/**",
    "**/test/**",
    "**/tests.rs",
    "**/test_*.py",
    "**/*_test.py",
    "**/*_test.go",
    "**/*.test.ts",
    "**/*.test.tsx",
    "**/*.test.mts",
    "**/*.test.cts",
    "**/*.spec.ts",
    "**/*.spec.tsx",
    "**/*.spec.mts",
    "**/*.spec.cts",
    "**/*_test.ts",
    "**/*_test.tsx",
    "**/*_test.mts",
    "**/*_test.cts",
    "**/*_spec.ts",
    "**/*_spec.tsx",
    "**/*_spec.mts",
    "**/*_spec.cts",
]

[[enforce]]
tool = "ruff"
codes = ["D100", "D104"]

[[enforce]]
tool = "ast-grep"
language = "typescript"
fix = "Open the file with a comment that says what it is for."

# The first thing in the file has to be a comment, apart from a #! line, comments that tools read and comments without
# a word. \P{L} is anything but a letter, in any script.
[enforce.rule]
kind = "program"
not = { has = { kind = "comment", nthChild = { position = 1, ofRule = { not = { any = [
    { kind = "hash_bang_line" },
    { kind = "comment", regex = '^(///\s*<|\P{L}*($|@ts-|@jsx|biome-ignore|ast-grep-ignore|eslint-(disable|enable|env)|prettier-ignore))' },
] } } } } }

[[enforce]]
tool = "ast-grep"
language = "go"
fix = "Open the file with a comment that says what it is for."

[enforce.rule]
kind = "source_file"
not = { has = { kind = "comment", nthChild = { position = 1, ofRule = { not = {
    kind = "comment",
    regex = '^(//(go:|line |export )|\P{L}*($|\+build|nolint(\s|:|$)|ast-grep-ignore))',
} } } } }

[[enforce]]
tool = "ast-grep"
language = "rust"
fix = "Open the file with a comment that says what it is for, such as: //! Shorten names."

[enforce.rule]
kind = "source_file"
not = { has = {
    any = [{ kind = "line_comment" }, { kind = "block_comment" }],
    # A comment with three slashes is about the first item, and not about the file.
    not = { regex = '^(///([^/]|$)|/\*\*[^*/])' },
    nthChild = { position = 1, ofRule = { not = { any = [
        { kind = "shebang" },
        { any = [{ kind = "line_comment" }, { kind = "block_comment" }], regex = '^\P{L}*($|ast-grep-ignore)' },
    ] } } },
} }
+++

One line at the top tells a reader whether this is the right file.
When the line is hard to write, the file probably does too much.
Tests don't need one, because their name already says what they test.
In Go, one file of a package opens with `// Package name …`. In the others, an
empty line after the comment keeps it out of the package's documentation.
In Rust, a line that starts with `//!` is about the file.

## Bad

```python
def initials(name: str) -> str:
    """Return the first letter of each part of a name."""
    return "".join(part[0] for part in name.split())
```

```typescript
export function initials(name: string): string {
  const parts = name.split(" ")
  return parts.map((part) => part.charAt(0)).join("")
}
```

```go
package names

// First returns the first letter of a name.
func First(name string) string {
	return name[:1]
}
```

```rust
/// Return the first letter of each part of a name.
pub fn initials(name: &str) -> String {
    name.split(' ').filter_map(|part| part.chars().next()).collect()
}
```

## Good

```python
"""Shorten names for places with little room."""


def initials(name: str) -> str:
    """Return the first letter of each part of a name."""
    return "".join(part[0] for part in name.split())
```

```typescript
// Shorten names for places with little room.

export function initials(name: string): string {
  const parts = name.split(" ")
  return parts.map((part) => part.charAt(0)).join("")
}
```

```go
// Shorten names for places with little room.

package names

// First returns the first letter of a name.
func First(name string) string {
	return name[:1]
}
```

```rust
//! Shorten names for places with little room.

/// Return the first letter of each part of a name.
pub fn initials(name: &str) -> String {
    name.split(' ').filter_map(|part| part.chars().next()).collect()
}
```
