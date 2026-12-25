+++
title = "Pass booleans by name"
tier = "core"
applies = ["**/*.py"]

[[enforce]]
tool = "ruff"
codes = ["FBT"]
+++

`link("/home", True)` doesn't say what is true.
A `*` before the parameter makes every caller write its name.

## Bad

```python
"""Build links."""


def link(path: str, secure: bool = True) -> str:
    """Return a full address."""
    scheme = "https" if secure else "http"
    return f"{scheme}://example.com{path}"
```

## Good

```python
"""Build links."""


def link(path: str, *, secure: bool = True) -> str:
    """Return a full address."""
    scheme = "https" if secure else "http"
    return f"{scheme}://example.com{path}"
```
