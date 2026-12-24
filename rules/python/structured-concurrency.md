+++
title = "Run concurrent work in a TaskGroup"
tier = "core"
applies = ["**/*.py"]

[[enforce]]
tool = "ast-grep"
patterns = ["asyncio.gather($$$ARGS)"]
fix = "Start each call with create_task inside async with asyncio.TaskGroup()."
+++

When one task fails, a TaskGroup cancels the others and reports every error.
With gather, the other tasks keep running after the first failure.

## Bad

```python
import asyncio


async def load_all(first, second):
    """Load both records."""
    return await asyncio.gather(first(), second())
```

## Good

```python
import asyncio


async def load_all(first, second):
    """Load both records."""
    async with asyncio.TaskGroup() as group:
        a = group.create_task(first())
        b = group.create_task(second())
    return a.result(), b.result()
```
