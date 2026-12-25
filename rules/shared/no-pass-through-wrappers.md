+++
title = "Call a function directly instead of wrapping it"
tier = "core"
applies = ["**/*.py", "**/*.ts", "**/*.tsx", "**/*.mts", "**/*.cts", "**/*.go", "**/*.rs"]

[[enforce]]
tool = "reviewer"
languages = ["typescript", "go", "rust"]
question = "Does every new function add something to the one it calls?"

[[enforce]]
tool = "ast-grep"
language = "python"
fix = "Delete this function and call the one inside it."

[enforce.rule]
kind = "function_definition"
# A decorator can add behavior, and Python itself calls methods such as __iter__.
not = { any = [
    { inside = { kind = "decorated_definition" } },
    { has = { field = "parameters", has = { nthChild = 1, regex = '^(self|cls)\b' } } },
    { has = { field = "body", has = { matches = "second-statement" } } },
] }
any = [
    { all = [
        { has = { field = "parameters", all = [
            { has = { nthChild = 1, matches = "first-parameter" } },
            { not = { has = { nthChild = 2 } } },
        ] } },
        { has = { field = "body", has = { kind = "return_statement", has = { matches = "call-with-one" } } } },
    ] },
    { all = [
        { has = { field = "parameters", all = [
            { has = { nthChild = 1, matches = "first-parameter" } },
            { has = { nthChild = 2, matches = "second-parameter" } },
            { not = { has = { nthChild = 3 } } },
        ] } },
        { has = { field = "body", has = { kind = "return_statement", has = { matches = "call-with-two" } } } },
    ] },
]

[enforce.utils.not-code]
any = [{ kind = "comment" }, { kind = "expression_statement", has = { kind = "string" } }]

[enforce.utils.second-statement]
nthChild = { position = 2, ofRule = { not = { matches = "not-code" } } }

[enforce.utils.first-parameter]
any = [
    { kind = "identifier", pattern = "$A" },
    { kind = "typed_parameter", has = { kind = "identifier", pattern = "$A" } },
]

[enforce.utils.second-parameter]
any = [
    { kind = "identifier", pattern = "$B" },
    { kind = "typed_parameter", has = { kind = "identifier", pattern = "$B" } },
]

# Only a plain or dotted name is called. In "-".join(words), the dash is what the function adds.
[enforce.utils.call-with-one]
any = [
    { pattern = "$CALLED($A)", has = { field = "function", regex = '^[\w.]+$' } },
    { kind = "await", has = { matches = "call-with-one" } },
]

[enforce.utils.call-with-two]
any = [
    { pattern = "$CALLED($A, $B)", has = { field = "function", regex = '^[\w.]+$' } },
    { kind = "await", has = { matches = "call-with-two" } },
]
+++

A function that only passes its arguments on is one more name to learn and one
more place to look. Keep it when it adds something, such as a check, a clearer
error or a default.

## Bad

```python
"""Read settings."""

from tomllib import loads


def parse(text: str) -> dict[str, object]:
    """Return the settings in a text."""
    return loads(text)
```

```python
"""Compare names."""

from difflib import get_close_matches


def similar(name: str, names: list[str]) -> list[str]:
    """Return the names that look like this one."""
    return get_close_matches(name, names)
```

```typescript
// Read settings.

export function parse(text: string): unknown {
  return JSON.parse(text)
}
```

```go
// Package notes cleans notes.
package notes

import "strings"

// Clean removes the space around a note.
func Clean(note string) string {
	return strings.TrimSpace(note)
}
```

## Good

```typescript
// Read settings.

export function parse(text: string): unknown {
  try {
    return JSON.parse(text)
  } catch (error) {
    throw new Error("these are not settings", { cause: error })
  }
}
```

```go
// Package notes cleans notes.
package notes

import "strings"

// Clean puts a note on one line, with one space between words.
func Clean(note string) string {
	return strings.Join(strings.Fields(note), " ")
}
```

```python
"""Read settings."""

from tomllib import TOMLDecodeError, loads


def parse(text: str) -> dict[str, object]:
    """Return the settings in a text."""
    try:
        return loads(text)
    except TOMLDecodeError as error:
        raise ValueError(f"these are not settings: {error}") from error
```
