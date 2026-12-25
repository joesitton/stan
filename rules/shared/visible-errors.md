+++
title = "Handle the errors you expect, and let the others through"
tier = "core"
applies = ["**/*.py", "**/*.ts", "**/*.tsx", "**/*.mts", "**/*.cts", "**/*.go", "**/*.rs"]

[[enforce]]
tool = "ruff"
codes = ["BLE001"]

[[enforce]]
tool = "golangci-lint"
linters = ["errcheck", "nilerr"]

[[enforce]]
tool = "reviewer"
languages = ["typescript"]
question = "Does each catch only handle the errors it expects, and throw the others again?"

[[enforce]]
tool = "reviewer"
languages = ["rust"]
question = "Is every unexpected error passed on, and not turned into a default or a panic?"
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

```typescript
// Read notes.

export async function read(path: string): Promise<string> {
  try {
    return await Bun.file(path).text()
  } catch {
    return ""
  }
}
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

```rust
//! Read notes.

use std::fs;

/// Return the notes, or nothing without a file.
pub fn read(path: &str) -> String {
    fs::read_to_string(path).unwrap_or_default()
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

```typescript
// Read notes.

export async function read(path: string): Promise<string> {
  try {
    return await Bun.file(path).text()
  } catch (error) {
    if (error instanceof Error && "code" in error && error.code === "ENOENT") {
      return ""
    }
    throw error
  }
}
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

```rust
//! Read notes.

use std::{fs, io};

/// Return the notes, or nothing without a file.
pub fn read(path: &str) -> io::Result<String> {
    match fs::read_to_string(path) {
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(String::new()),
        notes => notes,
    }
}
```
