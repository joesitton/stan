+++
title = "Chain an exception to its cause"
tier = "core"
applies = ["**/*.py"]

[[enforce]]
tool = "ruff"
codes = ["B904"]
+++

An exception raised inside an except block should say what caused it.
With `from error` the traceback shows the original failure as the cause,
and `from None` says that hiding it is deliberate.

## Bad

```python
"""Read settings."""


def port(text: str) -> int:
    """Return the port as a number."""
    try:
        return int(text)
    except ValueError:
        message = f"not a port: {text}"
        raise RuntimeError(message)
```

## Good

```python
"""Read settings."""


def port(text: str) -> int:
    """Return the port as a number."""
    try:
        return int(text)
    except ValueError as error:
        message = f"not a port: {text}"
        raise RuntimeError(message) from error
```
