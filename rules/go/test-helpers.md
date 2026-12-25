+++
title = "Make a failed test point at its cause"
tier = "guideline"
applies = ["**/*.go"]

[[enforce]]
tool = "golangci-lint"
linters = ["thelper"]

[[enforce]]
tool = "golangci-lint"
linters = ["testifylint"]
+++

With `t.Helper()`, a failure names the line of the test and not one inside the
helper. The most exact assertion says what was wrong, instead of only "false".

## Bad

```go
// Package notes checks notes.
package notes

import "testing"

// RequireText fails a test without a note.
func RequireText(t *testing.T, note string) {
	if note == "" {
		t.Fatal("the note is empty")
	}
}
```

```go
// Package notes checks notes.
package notes

import (
	"testing"

	"github.com/stretchr/testify/assert"
)

// RequireCount fails a test with another number of notes.
func RequireCount(t *testing.T, notes []string, count int) {
	t.Helper()
	assert.Equal(t, count, len(notes))
}
```

## Good

```go
// Package notes checks notes.
package notes

import (
	"testing"

	"github.com/stretchr/testify/assert"
)

// RequireCount fails a test with another number of notes.
func RequireCount(t *testing.T, notes []string, count int) {
	t.Helper()
	assert.Len(t, notes, count)
}
```
