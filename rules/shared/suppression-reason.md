+++
title = "Name the rule and the reason when you silence a tool"
tier = "core"
applies = ["**/*.py", "**/*.pyi", "**/*.ts", "**/*.tsx", "**/*.mts", "**/*.cts", "**/*.go"]

[[enforce]]
tool = "ast-grep"
language = "python"
fix = "Name the rule and give a reason, such as: noqa: F401 (kept for callers). Use ty: ignore[rule] for types, and fmt: skip # reason for layout."
# In each reason, \(\s*[^\s)] asks for more than empty brackets.
rule = { kind = "comment", any = [
    { regex = '(?i)#\s*((ruff|flake8)\s*:\s*)?noqa', not = { regex = '# (ruff: )?noqa: [A-Z]+[0-9]+(, [A-Z]+[0-9]+)* \(\s*[^\s)].*\)' } },
    { regex = '#\s*ruff\s*:\s*(ignore|disable|file-ignore)', not = { regex = '# ruff: (ignore|disable|file-ignore)\[[A-Z0-9, ]+\] \(\s*[^\s)].*\)' } },
    # ty skips a type: ignore comment that names a rule, so only its own form can carry a name.
    { regex = '#\s*(type|ty)\s*:\s*ignore', not = { regex = '# ty: ignore\[[a-z, -]+\] \(\s*[^\s)].*\)' } },
    { regex = '^[^A-Za-z]*ast-grep-ignore', not = { regex = '^# ast-grep-ignore: [a-z, -]+ \(\s*[^\s)].*\)' } },
    # The other forms stop working as soon as they carry a reason.
    { regex = '#\s*(fmt\s*:\s*(off|skip)|yapf\s*:\s*disable|(ruff\s*:\s*)?isort\s*:\s*(off|skip))', not = { regex = '# fmt: skip #\s*\S' } },
] }

# On the first line, an ignore comment silences the rule above in the whole file, itself included.
[[enforce]]
tool = "git-grep"
language = "python"
regex = '#[^A-Za-z]*ast-grep-ignore.*suppression-reason'
fix = "This rule cannot be silenced. Give each comment a reason instead."

[[enforce]]
tool = "ast-grep"
language = "typescript"
fix = "Name the rule and give a reason, such as: biome-ignore lint/suspicious/noExplicitAny: the old API returns anything. For types, use: @ts-expect-error (reason)."
# The tools accept an ignore at the start of any line of a comment, but not after other words.
rule = { kind = "comment", any = [
    # These two can't say which error they expect, and stay when it is gone.
    { regex = '(?mi)^[\s/*]*@ts-(ignore|nocheck)' },
    { regex = '(?m)^[\s/*]*@ts-expect-error[ \t]*($|[^\s(]|\(\s*\))' },
    # Biome itself asks for a reason. It also lets a comment silence a whole group, or every rule at once.
    { regex = '(?m)^[\s/*]*biome-ignore(-all|-start)?(\s+[^\s:]+)*\s+(lint|assist|syntax)(/\w+)?(\s|:|\(|$)' },
    { regex = '^[^A-Za-z]*ast-grep-ignore', not = { regex = '^// ast-grep-ignore: [a-z, -]+ \(\s*[^\s)].*\)' } },
] }

# In a block comment, the rule's name can be on a later line than ast-grep-ignore.
[[enforce]]
tool = "git-grep"
language = "typescript"
regex = 'suppression-reason-(typescript|tsx)'
fix = "This rule cannot be silenced. Give each comment a reason instead."

[[enforce]]
tool = "golangci-lint"
linters = ["nolintlint"]
settings = { nolintlint = { require-explanation = true, require-specific = true } }

[[enforce]]
tool = "ast-grep"
language = "go"
fix = "Name the linter and give a reason, such as: //nolint:gosec // only a checksum"
rule = { kind = "comment", any = [
    # These linters also read a comment of their own, which nolintlint doesn't look at.
    { regex = '(?m)^[\s/*]*(#nosec|gosec:disable|exhaustive:ignore|gocognit:ignore)' },
    # golangci-lint also accepts nolint after more slashes and in other spellings, which nolintlint misses. So this only
    # lets one form through, and not for all linters or for nolintlint itself.
    { regex = '^//[/\s]*nolint(\s|:|$)', not = {
        regex = '^//nolint:[a-z0-9]+(,[a-z0-9]+)* //\s*\S',
        not = { regex = '^//nolint:([a-z0-9]+,)*(all|nolintlint)[, ]' },
    } },
    { regex = '^[^A-Za-z]*ast-grep-ignore', not = { regex = '^// ast-grep-ignore: [a-z, -]+ \(\s*[^\s)].*\)' } },
] }

[[enforce]]
tool = "git-grep"
language = "go"
regex = 'suppression-reason-go'
fix = "This rule cannot be silenced. Give each comment a reason instead."
+++

A comment that silences a tool should say which rule it is about and why the
code is right. Without that, nobody can tell whether it is still needed.
To turn a rule off for a whole folder, add an exception to `stan.toml`.

## Bad

```python
"""Names that callers import from here."""

from json import loads  # noqa
```

```python
"""A number that isn't one."""

limit: int = "none"  # type: ignore
```

```python
"""A small table."""

# fmt: off
rows = [
    1, 0,
    0, 1,
]
# fmt: on
```

```python
# ast-grep-ignore: suppression-reason-python

from json import loads  # noqa
```

```typescript
// A number that isn't one.

// @ts-ignore
export const limit: number = "none"
```

```typescript
// ast-grep-ignore: suppression-reason-typescript

// @ts-nocheck
export const limit: number = "none"
```

```typescript
/* ast-grep-ignore:
   suppression-reason-typescript */

// @ts-nocheck
export const limit: number = "none"
```

```go
// Package sums compares files.
package sums

import "crypto/md5" //nolint:gosec

// Sum returns a checksum.
func Sum(text []byte) [16]byte {
	return md5.Sum(text) //nolint
}
```

```go
// Package sums compares files.
package sums

import "crypto/md5" // #nosec

// Sum returns a checksum.
func Sum(text []byte) [16]byte {
	return md5.Sum(text) // #nosec
}
```

```go
// ast-grep-ignore: suppression-reason-go

// Package sums compares files.
package sums

import "crypto/md5" // #nosec

// Sum returns a checksum.
func Sum(text []byte) [16]byte {
	return md5.Sum(text) // #nosec
}
```

## Good

```python
"""Names that callers import from here."""

from json import loads  # noqa: F401 (kept for callers)
```

```python
"""A number that isn't one."""

limit: int = "none"  # ty: ignore[invalid-assignment] (the old API wants text)
```

```python
"""A small table."""

rows = [1,0,  0,1]  # fmt: skip # two rows
```

```typescript
// A number that isn't one.

// @ts-expect-error (the old API wants text)
export const limit: number = "none"
```

```go
// Package sums compares files.
package sums

import "crypto/md5" //nolint:gosec // only compares files

// Sum returns a checksum.
func Sum(text []byte) [16]byte {
	return md5.Sum(text) //nolint:gosec // only compares files
}
```
