+++
title = "Import only public names"
tier = "core"
applies = ["**/*.py"]

[[enforce]]
tool = "ast-grep"
fix = "Import a public name, or make this one public in the module that owns it."

[enforce.rule]
kind = "identifier"
regex = '^_[^_]'
inside = { stopBy = "end", any = [{ kind = "import_from_statement" }, { kind = "import_statement" }] }
not = { any = [
    { inside = { kind = "aliased_import", field = "alias" } },
    # A package may use its own private modules, as in: from ._core import run, or: from . import _core
    { inside = { stopBy = "end", kind = "relative_import" } },
    { inside = { stopBy = "end", kind = "import_from_statement", has = { field = "module_name", regex = '^\.+$' } } },
] }
+++

A leading underscore means that the owner may change the name at any time.
When another module needs it, it should be public. A package may import its own
private modules, such as `._core`, but not the private names in them.

## Bad

```python
"""Look for a running loop."""

from asyncio import _get_running_loop


def is_running() -> bool:
    """Whether a loop runs in this thread."""
    return _get_running_loop() is not None
```

## Good

```python
"""Look for a running loop."""

from asyncio import get_running_loop


def is_running() -> bool:
    """Whether a loop runs in this thread."""
    try:
        get_running_loop()
    except RuntimeError:
        return False
    return True
```
