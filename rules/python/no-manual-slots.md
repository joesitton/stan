+++
title = "Let a dataclass declare its slots"
tier = "core"
applies = ["**/*.py"]

[[enforce]]
tool = "ast-grep"
fix = "Use @dataclass(slots=True), or leave the slots out."
rule = { kind = "assignment", has = { field = "left", regex = '^__slots__$' } }
+++

`__slots__` repeats the names of the fields, and a field that is missing from it
only fails when something sets it. `slots=True` takes the names from the fields.

## Bad

```python
"""Points on a map."""


class Point:
    """A place on the map."""

    __slots__ = ("x", "y")

    def __init__(self, x: int, y: int) -> None:
        """Remember the place."""
        self.x = x
        self.y = y
```

## Good

```python
"""Points on a map."""

from dataclasses import dataclass


@dataclass(slots=True)
class Point:
    """A place on the map."""

    x: int
    y: int
```
