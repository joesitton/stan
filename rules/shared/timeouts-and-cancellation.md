+++
title = "Give a caller a way to stop what waits"
tier = "core"
applies = ["**/*.py", "**/*.ts", "**/*.tsx", "**/*.mts", "**/*.cts", "**/*.go", "**/*.rs"]

[[enforce]]
tool = "golangci-lint"
linters = ["noctx"]

[[enforce]]
tool = "golangci-lint"
linters = ["contextcheck"]

[[enforce]]
tool = "reviewer"
languages = ["python", "typescript", "rust"]
question = "Can the caller stop everything that waits, with a timeout or a signal?"
+++

A request without a limit can wait forever, and keeps its caller waiting too.
Pass on what the caller gave you, so that one timeout covers all the work.

## Bad

```python
"""Load notes."""

from urllib.request import urlopen


def load() -> bytes:
    """Ask for the notes."""
    with urlopen("https://example.com/notes") as answer:
        return answer.read()
```

```typescript
// Load notes.

export async function load(): Promise<string> {
  const answer = await fetch("https://example.com/notes")
  return answer.text()
}
```

```go
// Package notes loads notes.
package notes

import "net/http"

// Load asks for the notes.
func Load(client *http.Client) (*http.Response, error) {
	return client.Get("https://example.com/notes")
}
```

```go
// Package notes loads notes.
package notes

import (
	"context"
	"net/http"
)

// Load asks for the notes.
func Load(ctx context.Context, client *http.Client) (*http.Response, error) {
	if err := ctx.Err(); err != nil {
		return nil, err
	}
	return ask(context.Background(), client)
}

func ask(ctx context.Context, client *http.Client) (*http.Response, error) {
	request, err := http.NewRequestWithContext(ctx, http.MethodGet, "https://example.com/notes", nil)
	if err != nil {
		return nil, err
	}
	return client.Do(request)
}
```

## Good

```python
"""Load notes."""

from urllib.request import urlopen


def load(timeout: float) -> bytes:
    """Ask for the notes, and wait this many seconds at most."""
    with urlopen("https://example.com/notes", timeout=timeout) as answer:
        return answer.read()
```

```typescript
// Load notes.

export async function load(signal: AbortSignal): Promise<string> {
  const answer = await fetch("https://example.com/notes", { signal })
  return answer.text()
}
```

```go
// Package notes loads notes.
package notes

import (
	"context"
	"net/http"
)

// Load asks for the notes.
func Load(ctx context.Context, client *http.Client) (*http.Response, error) {
	request, err := http.NewRequestWithContext(ctx, http.MethodGet, "https://example.com/notes", nil)
	if err != nil {
		return nil, err
	}
	return client.Do(request)
}
```
