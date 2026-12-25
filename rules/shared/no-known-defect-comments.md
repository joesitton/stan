+++
title = "Fix a known defect instead of writing it in a comment"
tier = "core"
applies = ["**/*.py", "**/*.ts", "**/*.tsx", "**/*.mts", "**/*.cts", "**/*.go", "**/*.rs"]

[[enforce]]
tool = "reviewer"
question = "Is the change free of comments that admit a defect, such as a TODO or \"for now\"?"
+++

Nobody looks for a defect in a comment, so it stays. Fix it in the same change.
When that is too much, tell the person who asked for the change what is wrong and
what it costs.

## Bad

```python
"""Read notes."""

from pathlib import Path


def read(path: Path) -> str:
    """Return the notes."""
    # TODO: fails when the notes aren't UTF-8
    return path.read_text(encoding="utf-8")
```

## Good

```python
"""Read notes."""

from pathlib import Path


def read(path: Path) -> str:
    """Return the notes."""
    try:
        return path.read_text(encoding="utf-8")
    except UnicodeDecodeError as error:
        raise ValueError(f"{path} isn't UTF-8") from error
```
