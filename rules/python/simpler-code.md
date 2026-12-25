+++
title = "Use the simpler form when Python has one"
tier = "guideline"
applies = ["**/*.py"]

[[enforce]]
tool = "ruff"
codes = ["A", "C4", "PERF", "PIE", "RET", "RSE", "SIM"]
+++

A comprehension, an early return or a plain condition says the same with less
to read. A name that hides a built-in, such as `list`, surprises whoever needs
the built-in later.

## Bad

```python
"""Pick names."""


def long_names(names: list[str]) -> list[str]:
    """Return the names with more than ten letters."""
    result = []
    for name in names:
        if len(name) > 10:
            result.append(name)
    return result
```

## Good

```python
"""Pick names."""


def long_names(names: list[str]) -> list[str]:
    """Return the names with more than ten letters."""
    return [name for name in names if len(name) > 10]
```
