+++
title = "Use the syntax of the Python version the repo runs on"
tier = "core"
applies = ["**/*.py"]

[[enforce]]
tool = "ruff"
codes = ["UP", "FURB"]
+++

Old spellings such as `Optional` and `List` need an import and say nothing more.
Ruff only asks for syntax that the version in `stan.toml` has.

## Bad

```python
"""Find names."""

from typing import List, Optional


def first(names: List[str]) -> Optional[str]:
    """Return the first name, if there is one."""
    return names[0] if names else None
```

## Good

```python
"""Find names."""


def first(names: list[str]) -> str | None:
    """Return the first name, if there is one."""
    return names[0] if names else None
```
