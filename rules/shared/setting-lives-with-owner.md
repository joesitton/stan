+++
title = "Keep a setting with the one part that uses it"
tier = "core"
applies = ["**/*.py", "**/*.ts", "**/*.tsx", "**/*.mts", "**/*.cts", "**/*.go", "**/*.rs"]

[[enforce]]
tool = "reviewer"
question = "Is a setting that only one part uses given to that part, and not set for the whole program?"
+++

A flag or an environment variable for the whole program looks as if everything
follows it. Set the value where the part is built, as its other settings are.

## Bad

```python
"""Send notes."""

from dataclasses import dataclass
import os

RETRIES = int(os.environ["NOTES_RETRIES"])


@dataclass(frozen=True)
class Sender:
    """Sends notes to a server."""

    address: str

    def attempts(self) -> range:
        """Count the times to try."""
        return range(RETRIES)
```

## Good

```python
"""Send notes."""

from dataclasses import dataclass


@dataclass(frozen=True)
class Sender:
    """Sends notes to a server."""

    address: str
    retries: int = 3

    def attempts(self) -> range:
        """Count the times to try."""
        return range(self.retries)
```
