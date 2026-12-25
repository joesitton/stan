+++
title = "Leave out the annotations future import"
tier = "core"
applies = ["**/*.py"]
since_python = "3.14"

[[enforce]]
tool = "ast-grep"
fix = "Delete the import. Python 3.14 reads annotations only when something asks for them."
rule = { kind = "future_import_statement", has = { field = "name", regex = '^annotations$' } }
+++

Since Python 3.14, an annotation may use a name that is defined further down.
The import isn't needed for that any more, and it turns annotations into text.

## Bad

```python
"""Nodes of a tree."""

from __future__ import annotations

from dataclasses import dataclass


@dataclass(frozen=True)
class Node:
    """A value, with the node above it."""

    value: int
    parent: Node | None = None
```

## Good

```python
"""Nodes of a tree."""

from dataclasses import dataclass


@dataclass(frozen=True)
class Node:
    """A value, with the node above it."""

    value: int
    parent: Node | None = None
```
