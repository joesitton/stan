+++
title = "Leave early instead of nesting"
tier = "guideline"
applies = ["**/*.go"]

[[enforce]]
tool = "golangci-lint"
linters = ["nestif"]
+++

Handle the special cases first and return. The main path then stays at the left,
and a reader doesn't have to remember the conditions around it.

## Bad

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
