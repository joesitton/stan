+++
title = "Raise an exception instead of asserting"
tier = "core"
applies = ["**/*.py"]
skip = ["**/tests/**"]

[[enforce]]
tool = "ruff"
codes = ["S101"]
+++

`python -O` removes every assert, and the check goes with it.
Tests may assert, because that is how pytest works.

## Bad

```python
"""Take payments."""


def receipt(amount: int) -> str:
    """Return the text for a payment."""
    assert amount > 0
    return f"paid {amount}"
```

## Good

```python
"""Take payments."""


def receipt(amount: int) -> str:
    """Return the text for a payment."""
    if amount <= 0:
        raise ValueError(f"nothing to pay: {amount}")
    return f"paid {amount}"
```
