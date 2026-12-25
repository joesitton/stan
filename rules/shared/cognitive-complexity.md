+++
title = "Keep functions simple enough to follow"
tier = "core"
applies = ["**/*.py"]

[[enforce]]
tool = "complexipy"
max = 15
+++

Cognitive complexity counts branches and loops, and counts them more the deeper
they are nested. Above 15, move a part with a clear purpose to its own function.

## Bad

```python
"""Total tables."""


def total(rows: list[list[int]]) -> int:
    """Add up the cells: odd ones, less the even ones above ten, and one for each other."""
    result = 0
    for row in rows:
        if row:
            for cell in row:
                if cell > 0:
                    if cell % 2:
                        result += cell
                    elif cell > 10:
                        result -= cell
                    else:
                        result += 1
    return result
```

## Good

```python
"""Total tables."""


def total(rows: list[list[int]]) -> int:
    """Add up the cells: odd ones, less the even ones above ten, and one for each other."""
    return sum(_worth(cell) for row in rows for cell in row if cell > 0)


def _worth(cell: int) -> int:
    if cell % 2:
        return cell
    return -cell if cell > 10 else 1
```
