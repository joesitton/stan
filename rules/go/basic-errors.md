+++
title = "Fix what can't be right"
tier = "core"
applies = ["**/*.go"]

[[enforce]]
tool = "golangci-lint"
linters = ["govet", "ineffassign", "staticcheck", "unused"]
+++

These are mistakes that compile: a value of the wrong type in a message, a
result nobody uses, or code nothing calls.

## Bad

```go
// Package notes counts notes.
package notes

import "fmt"

// Summary says how many notes there are.
func Summary(notes []string) string {
	return fmt.Sprintf("%d notes", notes[0])
}
```

```go
// Package notes counts notes.
package notes

// Count returns the number of notes.
func Count(notes []string) int {
	return len(notes)
}

func countTwice(notes []string) int {
	return 2 * len(notes)
}
```

```go
// Package notes counts notes.
package notes

// Count returns the number of notes and drafts.
func Count(notes, drafts []string) int {
	count := len(notes)
	count = len(drafts)
	return count
}
```

## Good

```go
// Package notes counts notes.
package notes

import "fmt"

// Summary says how many notes there are.
func Summary(notes []string) string {
	return fmt.Sprintf("%d notes", len(notes))
}
```
