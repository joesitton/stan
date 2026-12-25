+++
title = "Start each file with what it is for"
tier = "core"
applies = ["**/*.py"]

[[enforce]]
tool = "ruff"
codes = ["D100", "D104"]
+++

One line at the top tells a reader whether this is the right file.
When the line is hard to write, the file probably does too much.

## Bad

```python
def initials(name: str) -> str:
    """Return the first letter of each part of a name."""
    return "".join(part[0] for part in name.split())
```

## Good

```python
"""Shorten names for places with little room."""


def initials(name: str) -> str:
    """Return the first letter of each part of a name."""
    return "".join(part[0] for part in name.split())
```
