+++
title = "Mark private names with an underscore, not with __all__"
tier = "core"
applies = ["**/*.py"]

[[enforce]]
tool = "ast-grep"
fix = "Delete __all__, and start the names that are private with an underscore."
rule = { any = [{ kind = "assignment" }, { kind = "augmented_assignment" }], has = { field = "left", regex = '^__all__$' } }
+++

The underscore shows at every use that a name is private.
`__all__` repeats the names in a list that somebody has to keep up to date.

## Bad

```python
"""Clean names."""

__all__ = ["clean"]


def clean(name: str) -> str:
    """Return the name as we store it."""
    return trim(name).lower()


def trim(name: str) -> str:
    """Return the name without spaces around it."""
    return name.strip()
```

## Good

```python
"""Clean names."""


def clean(name: str) -> str:
    """Return the name as we store it."""
    return _trim(name).lower()


def _trim(name: str) -> str:
    return name.strip()
```
