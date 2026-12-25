+++
title = "Look for an error with errors.Is and errors.AsType"
tier = "core"
applies = ["**/*.go"]

[[enforce]]
tool = "golangci-lint"
linters = ["errorlint"]
+++

An error often comes wrapped in another one that says more. A plain comparison
then no longer finds it. Wrap with `%w`, so that callers can look inside.
Before Go 1.26, use `errors.As` instead of `errors.AsType`.

## Bad

```go
// Package notes reads notes.
package notes

import "io/fs"

// IsMissing says whether a note isn't there.
func IsMissing(err error) bool {
	return err == fs.ErrNotExist
}
```

```go
// Package notes reads notes.
package notes

import "fmt"

// Explain says which note an error is about.
func Explain(name string, err error) error {
	return fmt.Errorf("note %s: %v", name, err)
}
```

## Good

```go
// Package notes reads notes.
package notes

import (
	"errors"
	"fmt"
	"io/fs"
)

// IsMissing says whether a note isn't there.
func IsMissing(err error) bool {
	return errors.Is(err, fs.ErrNotExist)
}

// Path returns the path an error is about.
func Path(err error) string {
	if missing, ok := errors.AsType[*fs.PathError](err); ok {
		return missing.Path
	}
	return ""
}

// Explain says which note an error is about.
func Explain(name string, err error) error {
	return fmt.Errorf("note %s: %w", name, err)
}
```
