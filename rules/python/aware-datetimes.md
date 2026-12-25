+++
title = "Give every date and time a time zone"
tier = "core"
applies = ["**/*.py"]

[[enforce]]
tool = "ruff"
codes = ["DTZ"]
+++

A time without a zone means something else on every machine.
Comparing it with one that has a zone fails.

## Bad

```python
"""Tell the time."""

from datetime import datetime


def now() -> datetime:
    """Return the current time."""
    return datetime.now()
```

## Good

```python
"""Tell the time."""

from datetime import UTC, datetime


def now() -> datetime:
    """Return the current time."""
    return datetime.now(UTC)
```
