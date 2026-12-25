+++
title = "Handle the errors you expect, and let the others through"
tier = "core"
applies = ["**/*.py"]

[[enforce]]
tool = "ruff"
codes = ["BLE001"]
+++

Code that catches everything also hides its own mistakes, such as a misspelled
name. Name the error you can do something about.

## Bad

```python
"""Read notes."""

from pathlib import Path


def read(path: Path) -> str:
    """Return the notes, or nothing without a file."""
    try:
        return path.read_text()
    except Exception:
        return ""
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
