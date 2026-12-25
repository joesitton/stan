+++
title = "Use a class attribute for a value that never changes"
tier = "core"
applies = ["**/*.py"]

[[enforce]]
tool = "ast-grep"
fix = "Replace the property with a class attribute."

[enforce.rule]
kind = "function_definition"
all = [
    { has = { field = "name", pattern = "$NAME" } },
    { inside = { kind = "decorated_definition", has = {
        kind = "decorator",
        regex = '^@(functools\.)?(cached_)?property$',
    } } },
    { has = { field = "body", all = [
        { not = { has = { matches = "second-statement" } } },
        { has = { kind = "return_statement", has = { matches = "constant" } } },
    ] } },
    # An attribute can't replace these.
    { not = { any = [
        { inside = { kind = "decorated_definition", has = { kind = "decorator", regex = '^@([\w.]+\.)?abstractmethod$' } } },
        { inside = { kind = "decorated_definition", precedes = {
            stopBy = "end",
            kind = "decorated_definition",
            has = { kind = "decorator", has = { any = [{ pattern = "$NAME.setter" }, { pattern = "$NAME.deleter" }] } },
        } } },
        { inside = {
            stopBy = { kind = "class_definition" },
            kind = "class_definition",
            has = { field = "superclasses", regex = '(Enum|Flag)\b' },
        } },
    ] } },
]

[enforce.utils.not-code]
any = [{ kind = "comment" }, { kind = "expression_statement", has = { kind = "string" } }]

[enforce.utils.second-statement]
nthChild = { position = 2, ofRule = { not = { matches = "not-code" } } }

[enforce.utils.constant]
any = [
    { kind = "string", not = { has = { kind = "interpolation" } } },
    { kind = "integer" },
    { kind = "float" },
    { kind = "true" },
    { kind = "false" },
    { kind = "none" },
    { kind = "unary_operator", has = { field = "argument", any = [{ kind = "integer" }, { kind = "float" }] } },
    { kind = "tuple", not = { has = { not = { any = [{ matches = "constant" }, { regex = '^[(),]$' }] } } } },
]
+++

A property promises that something is worked out from the object.
An attribute says in one line that every object has the same value.
In an Enum, an attribute would be another member, so a property is right there.

## Bad

```python
"""Shapes."""


class Square:
    """A shape with four equal sides."""

    @property
    def sides(self) -> int:
        """How many sides it has."""
        return 4
```

## Good

```python
"""Shapes."""


class Square:
    """A shape with four equal sides."""

    sides = 4
```
