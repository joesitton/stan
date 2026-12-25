+++
title = "Handle paths with pathlib"
tier = "core"
applies = ["**/*.py"]

[[enforce]]
tool = "ruff"
codes = ["PTH"]
+++

A `Path` says that a value is a path, and has the operations for it.
A string can be anything, and `os.path` calls nest from the inside out.

## Bad

```python
"""Find settings."""

import os


def settings(folder: str) -> str:
    """Return the path of the settings."""
    return os.path.join(folder, "settings.toml")
```

## Good

```python
"""Find settings."""

from pathlib import Path


def settings(folder: Path) -> Path:
    """Return the path of the settings."""
    return folder / "settings.toml"
```
