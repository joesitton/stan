+++
title = "Keep log messages constant, and pass values separately"
tier = "core"
applies = ["**/*.py"]

[[enforce]]
tool = "ruff"
codes = ["G", "LOG"]
+++

With a constant message, every entry of one kind can be found and counted.
The values are only turned into text when the entry is written.

## Bad

```python
"""Start jobs."""

import logging

log = logging.getLogger(__name__)


def start(name: str) -> None:
    """Start a job."""
    log.info(f"starting {name}")
```

## Good

```python
"""Start jobs."""

import logging

log = logging.getLogger(__name__)


def start(name: str) -> None:
    """Start a job."""
    log.info("starting %s", name)
```
