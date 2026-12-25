+++
title = "Leave no unused imports, unused variables or undefined names"
tier = "core"
applies = ["**/*.py"]

[[enforce]]
tool = "ruff"
# Every E7 code except E741, which objects to short names such as l.
codes = ["F", "E4", "E70", "E71", "E72", "E73", "E742", "E743", "E9"]
+++

An undefined name fails as soon as its line runs. Unused code makes the reader
look for a use that isn't there, and often shows that something was forgotten.

## Bad

```python
"""Greet people."""

import os


def greet(name: str) -> str:
    """Return a greeting."""
    greeting = "Hello"
    return f"{greting}, {name}"
```

## Good

```python
"""Greet people."""


def greet(name: str) -> str:
    """Return a greeting."""
    greeting = "Hello"
    return f"{greeting}, {name}"
```
