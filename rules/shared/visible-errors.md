+++
title = "Handle the errors you expect, and let the others through"
tier = "core"
applies = ["**/*.py", "**/*.go"]

[[enforce]]
tool = "ruff"
codes = ["BLE001"]

[[enforce]]
tool = "golangci-lint"
linters = ["errcheck", "nilerr"]
+++

Code that catches everything also hides its own mistakes, such as a misspelled
name. Name the error you can do something about. In Go, look at every error that
a call returns, and pass on the ones you don't expect.

## Bad

```python
"""Read notes."""

from pathlib import Path


def read(path: Path) -> str:
    """Return the notes, or nothing without a file."""
    try:
        return path.read_text()
    except Exception:
        return ""
```

```go
// Package notes removes notes.
package notes

import "os"

// Remove deletes a note.
func Remove(path string) {
	os.Remove(path)
}
```

```go
// Package notes removes notes.
package notes

import "os"

// Remove deletes a note.
func Remove(path string) error {
	if err := os.Remove(path); err != nil {
		return nil
	}
	return nil
}
```

## Good

```python
"""Read notes."""

from pathlib import Path


def read(path: Path) -> str:
    """Return the notes, or nothing without a file."""
    try:
        return path.read_text()
    except FileNotFoundError:
        return ""
```

```go
// Package notes removes notes.
package notes

import (
	"errors"
	"io/fs"
	"os"
)

// Remove deletes a note, if it is there.
func Remove(path string) error {
	err := os.Remove(path)
	if errors.Is(err, fs.ErrNotExist) {
		return nil
	}
	return err
}
```
