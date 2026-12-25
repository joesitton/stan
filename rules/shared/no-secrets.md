+++
title = "Keep secrets out of the repo"
tier = "core"
applies = ["**"]

[[enforce]]
tool = "betterleaks"
+++

Anyone who can read the repo can use a secret in it, and deleting it later
leaves it in the history. Read it from the environment instead. When one did get
in, make a new one first, and then remove the old one.

This also covers the code that `exclude` in `stan.toml` keeps from other tools.
For a value that only looks like a secret, add an exception for its file.

## Bad

```python
"""Ask for notes."""

TOKEN = "the token itself"
```

## Good

```python
"""Ask for notes."""

import os


def token() -> str:
    """Return the token of whoever runs this."""
    return os.environ["NOTES_TOKEN"]
```
