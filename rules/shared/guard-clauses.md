+++
title = "Leave early instead of nesting"
tier = "guideline"
applies = ["**/*.py", "**/*.ts", "**/*.tsx", "**/*.mts", "**/*.cts", "**/*.go", "**/*.rs"]

[[enforce]]
tool = "golangci-lint"
linters = ["nestif"]

[[enforce]]
tool = "reviewer"
languages = ["python", "typescript", "rust"]
question = "Do functions handle the special cases first and return, instead of nesting the main path?"
+++

Handle the special cases first and return. The main path then stays at the left,
and a reader doesn't have to remember the conditions around it.

## Bad

```python
"""Shorten notes."""


def shorten(note: str, limit: int, *, is_public: bool) -> str:
    """Return the start of a note."""
    if is_public:
        if note:
            return note[:limit]
        return "empty"
    return "private"
```

```typescript
// Shorten notes.

export function shorten(note: string, limit: number, isPublic: boolean): string {
  if (isPublic) {
    if (note !== "") {
      return note.slice(0, limit)
    }
    return "empty"
  }
  return "private"
}
```

```go
// Package notes shortens notes.
package notes

// Shorten returns the start of a note.
func Shorten(note string, limit int, isPublic bool) string {
	if isPublic {
		if note != "" {
			if len(note) > limit {
				if limit > 0 {
					return note[:limit]
				}
				return ""
			}
			return note
		}
		return "empty"
	}
	return "private"
}
```

## Good

```python
"""Shorten notes."""


def shorten(note: str, limit: int, *, is_public: bool) -> str:
    """Return the start of a note."""
    if not is_public:
        return "private"
    if not note:
        return "empty"
    return note[:limit]
```

```typescript
// Shorten notes.

export function shorten(note: string, limit: number, isPublic: boolean): string {
  if (!isPublic) {
    return "private"
  }
  if (note === "") {
    return "empty"
  }
  return note.slice(0, limit)
}
```

```go
// Package notes shortens notes.
package notes

// Shorten returns the start of a note.
func Shorten(note string, limit int, isPublic bool) string {
	if !isPublic {
		return "private"
	}
	if note == "" {
		return "empty"
	}
	return note[:max(0, min(limit, len(note)))]
}
```
