+++
title = "Give a caller a way to stop what waits"
tier = "core"
applies = ["**/*.go"]

[[enforce]]
tool = "golangci-lint"
linters = ["noctx"]

[[enforce]]
tool = "golangci-lint"
linters = ["contextcheck"]
+++

A request without a limit can wait forever, and keeps its caller waiting too.
Pass on what the caller gave you, so that one timeout covers all the work.

## Bad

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
