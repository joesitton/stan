+++
title = "Run programs without a shell, and check that they worked"
tier = "core"
applies = ["**/*.py"]

[[enforce]]
tool = "ruff"
codes = ["S602", "S605", "PLW1510"]
+++

A shell runs whatever ends up in the command, so a folder called `; rm -rf ~`
does harm. Without an explicit `check`, a program that fails looks like one
that worked.

## Bad

```python
"""List files."""

import subprocess


def files(folder: str) -> str:
    """Return the names of the files in a folder."""
    done = subprocess.run("ls " + folder, shell=True, capture_output=True, text=True)
    return done.stdout
```

## Good

```python
"""List files."""

import subprocess


def files(folder: str) -> str:
    """Return the names of the files in a folder."""
    done = subprocess.run(["ls", folder], check=True, capture_output=True, text=True)
    return done.stdout
```
