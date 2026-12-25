+++
title = "Run concurrent work in a TaskGroup"
tier = "core"
applies = ["**/*.py"]
since_python = "3.11"

[[enforce]]
tool = "ast-grep"
rule = { pattern = "asyncio.gather($$$ARGS)" }
fix = "Start each call with create_task inside async with asyncio.TaskGroup()."
+++

When one task fails, a TaskGroup cancels the others and reports every error.
With gather, the other tasks keep running after the first failure.

## Bad

```python
"""Load records."""

import asyncio


async def load_all(first, second) -> tuple[str, str]:
    """Load both records."""
    return await asyncio.gather(first(), second())
```

## Good

```python
"""Load records."""

import asyncio


async def load_all(first, second) -> tuple[str, str]:
    """Load both records."""
    async with asyncio.TaskGroup() as group:
        a = group.create_task(first())
        b = group.create_task(second())
    return a.result(), b.result()
```
