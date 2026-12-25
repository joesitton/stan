+++
title = "Avoid calls that are known to be unsafe"
tier = "core"
applies = ["**/*.go"]

# G104 is about errors that nobody handles, which the visible-errors rule already reports. G304 reports almost every file
# that is opened by a path from a variable, which most programs do.
[[enforce]]
tool = "golangci-lint"
linters = ["gosec"]
settings = { gosec = { excludes = ["G104", "G304"] } }
+++

Weak hashes, open file permissions and commands built from input are easy to
write and hard to notice later. When one is safe where it is, say why in a
`//nolint:gosec` comment.

## Bad

```go
// Package notes names notes.
package notes

import (
	"crypto/md5"
	"encoding/hex"
)

// Name returns a name that depends only on the text.
func Name(text string) string {
	sum := md5.Sum([]byte(text))
	return hex.EncodeToString(sum[:])
}
```

## Good

```go
// Package notes names notes.
package notes

import (
	"crypto/sha256"
	"encoding/hex"
	"os"
)

// Name returns a name that depends only on the text of a note.
func Name(path string) (string, error) {
	text, err := os.ReadFile(path)
	if err != nil {
		return "", err
	}
	sum := sha256.Sum256(text)
	return hex.EncodeToString(sum[:]), nil
}
```
