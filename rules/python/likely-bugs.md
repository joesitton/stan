+++
title = "Fix code that is probably a bug"
tier = "core"
applies = ["**/*.py"]

[[enforce]]
tool = "ruff"
# Every stable B code except B904, which python/exception-chaining owns.
codes = ["B0", "B905", "B911", "B912", "PLE", "ASYNC", "RUF"]
+++

These checks find code that runs but rarely does what it looks like.
In the example, every call without a list shares the same one,
so names from earlier calls show up in later ones.

## Bad

```python
"""Collect names."""


def add(name: str, names: list[str] = []) -> list[str]:
    """Return the names with one more."""
    names.append(name)
    return names
```

## Good

```python
"""Collect names."""


def add(name: str, names: list[str] | None = None) -> list[str]:
    """Return the names with one more."""
    return [*(names or []), name]
```
