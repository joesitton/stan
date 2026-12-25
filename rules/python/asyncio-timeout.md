+++
title = "Limit waiting with asyncio.timeout"
tier = "core"
applies = ["**/*.py"]
since_python = "3.11"

[[enforce]]
tool = "ast-grep"
rule = { pattern = "asyncio.wait_for($$$ARGS)" }
fix = "Put the awaits inside async with asyncio.timeout()."
+++

One `asyncio.timeout` can cover several awaits, and it shows which code has to
finish in time. `wait_for` wraps a single call in a task of its own.

## Bad

```python
"""Load records in time."""

import asyncio


async def load(call) -> str:
    """Load a record within five seconds."""
    return await asyncio.wait_for(call(), timeout=5)
```

## Good

```python
"""Load records in time."""

import asyncio


async def load(call) -> str:
    """Load a record within five seconds."""
    async with asyncio.timeout(5):
        return await call()
```
