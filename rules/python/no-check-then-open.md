+++
title = "Use a file and handle its absence, instead of checking first"
tier = "core"
applies = ["**/*.py"]

[[enforce]]
tool = "ast-grep"
fix = "Use the file inside try, and handle FileNotFoundError."

# A file is used in code that only runs when a check has found it.
[enforce.rule]
all = [{ matches = "use" }, { any = [
    { inside = {
        stopBy = "end",
        any = [{ kind = "if_statement" }, { kind = "elif_clause" }],
        field = "consequence",
        has = { field = "condition", matches = "found" },
    } },
    { inside = { stopBy = "end", kind = "else_clause", inside = {
        kind = "if_statement",
        has = { field = "condition", matches = "missing" },
    } } },
    { matches = "one-line-branch" },
    { inside = { stopBy = "end", matches = "one-line-branch" } },
    # The code above it leaves when the file is missing.
    { inside = { stopBy = "end", follows = { stopBy = "end", kind = "if_statement", all = [
        { has = { field = "condition", matches = "missing" } },
        { has = { field = "consequence", has = { any = [
            { kind = "return_statement" },
            { kind = "raise_statement" },
            { kind = "continue_statement" },
            { kind = "break_statement" },
        ] } } },
    ] } } },
] }]

[enforce.utils.use]
any = [
    { pattern = "open($PATH)" },
    { pattern = "open($PATH, $$$)" },
    { pattern = "$PATH.open($$$)" },
    { pattern = "$PATH.read_text($$$)" },
    { pattern = "$PATH.read_bytes($$$)" },
    { pattern = "$PATH.unlink($$$)" },
]
# Opening a file to write creates it when it is missing, so there the check decides something.
not = { has = { field = "arguments", has = { any = [
    { kind = "string", regex = '''^["'][bt+]*[awx][bt+]*["']$''' },
    { kind = "keyword_argument", regex = '''^mode\s*=\s*["'][bt+]*[awx]''' },
] } } }

# A condition that only holds when the file is there.
[enforce.utils.found]
any = [
    { pattern = "$PATH.exists()" },
    { pattern = "$PATH.is_file()" },
    { pattern = "os.path.exists($PATH)" },
    { pattern = "os.path.isfile($PATH)" },
    { kind = "parenthesized_expression", has = { matches = "found" } },
    { kind = "boolean_operator", all = [
        { has = { field = "operator", regex = '^and$' } },
        { has = { matches = "found" } },
    ] },
]

# A condition that always holds when the file is missing.
[enforce.utils.missing]
any = [
    { kind = "not_operator", has = { matches = "found" } },
    { kind = "parenthesized_expression", has = { matches = "missing" } },
    { kind = "boolean_operator", all = [
        { has = { field = "operator", regex = '^or$' } },
        { has = { matches = "missing" } },
    ] },
]

# The parts of `a if condition else b` are its first, second and third child.
[enforce.utils.one-line-branch]
any = [
    { nthChild = 1, inside = { kind = "conditional_expression", has = { nthChild = 2, matches = "found" } } },
    { nthChild = 3, inside = { kind = "conditional_expression", has = { nthChild = 2, matches = "missing" } } },
]
+++

Another program can delete the file between the check and its use, so the code
needs to handle a missing file anyway. Then the check adds nothing.
Writing is different: it creates a missing file, so a check may be needed.

## Bad

```python
"""Read notes."""

from pathlib import Path


def read(path: Path) -> str:
    """Return the notes, or nothing without a file."""
    return path.read_text() if path.exists() else ""
```

```python
"""Read notes."""

from pathlib import Path


def read(path: Path) -> str:
    """Return the notes, or nothing without a file."""
    if not path.is_file():
        return ""
    with path.open() as file:
        return file.read()
```

## Good

```python
"""Read notes."""

from pathlib import Path


def read(path: Path) -> str:
    """Return the notes, or nothing without a file."""
    try:
        return path.read_text()
    except FileNotFoundError:
        return ""
```

```python
"""Update notes, but only when there are any."""

from pathlib import Path


def update(notes: Path, text: str) -> None:
    """Replace the notes, without creating the file."""
    if notes.exists():
        notes.write_text(text)
```
