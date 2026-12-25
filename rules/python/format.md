+++
title = "Let Ruff format the code and sort the imports"
tier = "core"
applies = ["**/*.py"]

[[enforce]]
tool = "ruff-format"

[[enforce]]
tool = "ruff"
codes = ["I"]
+++

One tool decides the layout, so nobody has to discuss it in review.
`mise run format` fixes all of it.

## Bad

```python
"""Read a limit."""

import sys
import os


def limit() -> int:
    """Return the limit, or the largest number without one."""
    return int( os.environ.get('LIMIT', sys.maxsize) )
```

## Good

```python
"""Read a limit."""

import os
import sys


def limit() -> int:
    """Return the limit, or the largest number without one."""
    return int(os.environ.get("LIMIT", sys.maxsize))
```
