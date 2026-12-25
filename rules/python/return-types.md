+++
title = "Say what every function returns"
tier = "core"
applies = ["**/*.py"]
skip = ["**/tests/**"]

[[enforce]]
tool = "ruff"
codes = ["ANN2"]
+++

The return type is part of what a function promises. With it, the type checker
finds a wrong return where it happens, not in some caller.
Tests return nothing, so they don't need one.

## Bad

```python
"""Double numbers."""


def double(number: int):
    """Return twice the number."""
    return number * 2
```

## Good

```python
"""Double numbers."""


def double(number: int) -> int:
    """Return twice the number."""
    return number * 2
```
