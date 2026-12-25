+++
title = "Narrow types instead of casting or hiding imports"
tier = "core"
applies = ["**/*.py"]

[[enforce]]
tool = "ast-grep"
fix = "Check the value with isinstance instead of cast, and import what TYPE_CHECKING hides normally."

[enforce.rule]
any = [
    { kind = "dotted_name", regex = '^(cast|TYPE_CHECKING)$', inside = {
        kind = "import_from_statement",
        stopBy = "end",
        has = { field = "module_name", matches = "typing" },
    } },
    { all = [
        { pattern = "$MODULE.$NAME" },
        { has = { field = "attribute", regex = '^(cast|TYPE_CHECKING)$' } },
        { any = [
            { has = { field = "object", matches = "typing" } },
            # The module has another name here, as after: import typing as t
            { inside = { stopBy = "end", kind = "module", has = { stopBy = "end", kind = "aliased_import", all = [
                { has = { field = "name", matches = "typing" } },
                { has = { field = "alias", pattern = "$MODULE" } },
            ] } } },
        ] },
    ] },
]

[enforce.utils.typing]
regex = '^typing(_extensions)?$'
+++

`cast` checks nothing, so a wrong one moves the error to some later line.
`TYPE_CHECKING` hides an import cycle that should be taken apart.

## Bad

```python
"""Read names."""

import json
from typing import cast


def name(text: str) -> str:
    """Return the name in a JSON text."""
    return cast(str, json.loads(text))
```

```python
"""Total numbers."""

import typing

if typing.TYPE_CHECKING:
    from collections.abc import Iterable


def total(numbers: Iterable[int]) -> int:
    """Return the sum of the numbers."""
    return sum(numbers, start=0)
```

## Good

```python
"""Read names."""

import json


def name(text: str) -> str:
    """Return the name in a JSON text."""
    value = json.loads(text)
    if not isinstance(value, str):
        raise TypeError(f"not a name: {text}")
    return value
```
