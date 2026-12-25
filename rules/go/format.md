+++
title = "Let the formatter decide the layout"
tier = "core"
applies = ["**/*.go"]

[[enforce]]
tool = "golangci-format"
formatters = ["gci", "gofumpt"]
settings = { gci = { sections = ["standard", "default", "localmodule"] } }
+++

Nobody has to think about layout, and a diff shows only what changed.
Imports come in three groups: Go's own, other modules, and this one.
`mise run format` does all of it.

## Bad

```go
// Package notes joins notes.
package notes

import "strings"

// Join puts notes on one line.
func Join(notes []string) string {

	return strings.Join(notes, " ")
}
```

```go
// Package notes checks notes.
package notes

import (
	"testing"

	"example.com/notes/names"
	"github.com/stretchr/testify/assert"
)

// RequireName fails a test with another name.
func RequireName(t *testing.T, got, want string) {
	t.Helper()
	assert.Equal(t, want, names.Clean(got))
}
```

## Good

```go
// Package notes checks notes.
package notes

import (
	"testing"

	"github.com/stretchr/testify/assert"

	"example.com/notes/names"
)

// RequireName fails a test with another name.
func RequireName(t *testing.T, got, want string) {
	t.Helper()
	assert.Equal(t, want, names.Clean(got))
}
```

```go
// Package notes joins notes.
package notes

import "strings"

// Join puts notes on one line.
func Join(notes []string) string {
	return strings.Join(notes, " ")
}
```
