+++
title = "Start each file with what it is for"
tier = "core"
applies = ["**/*.py", "**/*.ts", "**/*.tsx", "**/*.mts", "**/*.cts"]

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
+++

One line at the top tells a reader whether this is the right file.
When the line is hard to write, the file probably does too much.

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
