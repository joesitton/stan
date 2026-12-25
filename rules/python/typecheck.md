+++
title = "Keep the types right"
tier = "core"
applies = ["**/*.py"]

[[enforce]]
tool = "ty"
+++

ty reads the types that are written down and reports code that breaks them.
`mise run typecheck` runs it, and a warning fails too.

## Bad

```python
"""Double numbers."""


def double(number: int) -> int:
    """Return twice the number."""
    return str(number * 2)
```

## Good

```python
"""Double numbers."""


def double(number: int) -> int:
    """Return twice the number."""
    return number * 2
```
