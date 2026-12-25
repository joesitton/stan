+++
title = "Keep state in an object, not in a global"
tier = "core"
applies = ["**/*.py"]

[[enforce]]
tool = "ruff"
codes = ["PLW0603"]
+++

Any function can change a global, so a reader can't tell what a call depends on,
and tests influence each other. An object shows who owns the state.

## Bad

```python
"""Count visits."""

count = 0


def visit() -> int:
    """Count a visit, and return how many there were."""
    global count
    count += 1
    return count
```

## Good

```python
"""Count visits."""

from dataclasses import dataclass


@dataclass
class Counter:
    """How many visits there were."""

    count: int = 0

    def visit(self) -> int:
        """Count a visit, and return how many there were."""
        self.count += 1
        return self.count
```
