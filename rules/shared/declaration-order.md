+++
title = "Put public code first, and helpers below their callers"
tier = "core"
applies = ["**/*.py", "**/*.ts", "**/*.tsx", "**/*.mts", "**/*.cts"]

[[enforce]]
tool = "conga"
+++

A file then reads from top to bottom: what it offers comes first, and how it
works follows in the order you need it. `mise run format` moves the code.

## Bad

```python
"""Greet people."""


def _polite(name: str) -> str:
    return f"dear {name}"


def greet(name: str) -> str:
    """Return a greeting."""
    return f"Hello, {_polite(name)}"
```

```typescript
// Greet people.

function polite(name: string): string {
  return `dear ${name}`
}

export function greet(name: string): string {
  return `Hello, ${polite(name)}`
}
```

## Good

```python
"""Greet people."""


def greet(name: str) -> str:
    """Return a greeting."""
    return f"Hello, {_polite(name)}"


def _polite(name: str) -> str:
    return f"dear {name}"
```

```typescript
// Greet people.

export function greet(name: string): string {
  return `Hello, ${polite(name)}`
}

function polite(name: string): string {
  return `dear ${name}`
}
```
